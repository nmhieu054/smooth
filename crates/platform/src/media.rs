//! What is playing, from whichever app plays it.
use crate::image::{self, Pixels};
use crate::Post;
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::time::Instant;
use windows::core::*;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Storage::Streams::*;

type Session = GlobalSystemMediaTransportControlsSession;
type Manager = GlobalSystemMediaTransportControlsSessionManager;

#[derive(Clone, Debug)]
pub struct Track {
    pub app: String,
    pub title: String,
    pub artist: String,
    pub cover: Option<Arc<Pixels>>,
    pub playing: bool,
    /// Seconds at the moment `at`.
    pub position: f64,
    pub duration: f64,
    pub at: Instant,
    pub can_next: bool,
    pub can_prev: bool,
    pub can_seek: bool,
    /// How many apps offer something to play.
    pub sources: usize,
}
impl Track {
    pub fn now(&self) -> f64 {
        let p = self.position + if self.playing { self.at.elapsed().as_secs_f64() } else { 0.0 };
        if self.duration > 0.0 {
            p.min(self.duration)
        } else {
            p
        }
    }
}
impl PartialEq for Track {
    fn eq(&self, o: &Self) -> bool {
        let same_cover = match (&self.cover, &o.cover) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        same_cover
            && (&self.app, &self.title, &self.artist, self.playing, self.duration, self.can_next, self.can_prev, self.can_seek, self.sources)
                == (&o.app, &o.title, &o.artist, o.playing, o.duration, o.can_next, o.can_prev, o.can_seek, o.sources)
            && (self.now() - o.now()).abs() < 1.5
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    /// Sessions came or went; look again.
    Sessions,
    /// Something about the current one changed.
    Changed,
    /// Title or cover changed.
    Song,
    Toggle,
    Next,
    Prev,
    Seek(f64),
    /// Follow the next app that has something to play.
    Other,
}

const TICKS: f64 = 1e7;

fn cover(r: &IRandomAccessStreamReference) -> Option<Pixels> {
    let s = r.OpenReadAsync().ok()?.join().ok()?;
    let n = s.Size().ok()?;
    if n == 0 || n > 20_000_000 {
        return None;
    }
    let rd = DataReader::CreateDataReader(&s.GetInputStreamAt(0).ok()?).ok()?;
    rd.LoadAsync(n as u32).ok()?.join().ok()?;
    let mut b = vec![0u8; n as usize];
    rd.ReadBytes(&mut b).ok()?;
    image::decode(&b, 400).ok()
}

/// What a player says about itself.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Player {
    /// Some only keep a speaker awake and never say what they play.
    named: bool,
    playing: bool,
}
/// Which one to show. Windows' own choice stands as long as it has a title; without one it would hide the others.
fn choose(all: &[Player], picked: Option<usize>, current: Option<usize>, before: Option<usize>) -> Option<usize> {
    let named = |i: &usize| all.get(*i).is_some_and(|p| p.named);
    let playing = |i: &usize| named(i) && all[*i].playing;
    let any = |f: &dyn Fn(&usize) -> bool| (0..all.len()).find(|i| f(i));
    picked.filter(named).or(current.filter(named)).or(before.filter(playing)).or_else(|| any(&playing)).or(before.filter(named)).or_else(|| any(&named)).or(current)
}
fn player(s: &Session) -> Player {
    let title = s.TryGetMediaPropertiesAsync().and_then(|a| a.join()).and_then(|p| p.Title());
    let state = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus());
    Player { named: title.is_ok_and(|t| !t.is_empty()), playing: state.is_ok_and(|s| s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing) }
}

/// One that is not shown, in case it gets a title or starts to play.
struct Aside {
    session: Session,
    tokens: [i64; 2],
}
impl Aside {
    fn new(session: Session, tx: &Sender<Cmd>) -> Result<Aside> {
        let (a, b) = (tx.clone(), tx.clone());
        let tokens = [
            session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                let _ = a.send(Cmd::Sessions);
                Ok(())
            }))?,
            session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                let _ = b.send(Cmd::Sessions);
                Ok(())
            }))?,
        ];
        Ok(Aside { session, tokens })
    }
}
impl Drop for Aside {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.tokens[0]);
        let _ = self.session.RemovePlaybackInfoChanged(self.tokens[1]);
    }
}

struct Watch {
    session: Session,
    tokens: [i64; 3],
}
impl Watch {
    fn new(session: Session, tx: &Sender<Cmd>) -> Result<Watch> {
        let send = |c: Cmd| {
            let tx = tx.clone();
            move || {
                let _ = tx.send(c);
                Ok(())
            }
        };
        let (a, b, c) = (send(Cmd::Song), send(Cmd::Changed), send(Cmd::Changed));
        let tokens = [
            session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| a()))?,
            session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| b()))?,
            session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| c()))?,
        ];
        Ok(Watch { session, tokens })
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.tokens[0]);
        let _ = self.session.RemovePlaybackInfoChanged(self.tokens[1]);
        let _ = self.session.RemoveTimelinePropertiesChanged(self.tokens[2]);
    }
}

fn read(s: &Session, song: &(String, String, Option<Arc<Pixels>>), sources: usize) -> Result<Track> {
    let i = s.GetPlaybackInfo()?;
    let c = i.Controls()?;
    let t = s.GetTimelineProperties()?;
    let playing = i.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let end = t.EndTime()?.Duration as f64 / TICKS - t.StartTime()?.Duration as f64 / TICKS;
    // The position is as old as its timestamp says.
    let stamp = t.LastUpdatedTime()?.UniversalTime as f64 / TICKS - 11_644_473_600.0;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    let age = if playing && stamp > 1e9 { (now - stamp).clamp(0.0, 6.0 * 3600.0) } else { 0.0 };
    Ok(Track {
        app: s.SourceAppUserModelId()?.to_string(),
        title: song.0.clone(),
        artist: song.1.clone(),
        cover: song.2.clone(),
        playing,
        position: (t.Position()?.Duration as f64 / TICKS + age).max(0.0),
        duration: end.max(0.0),
        at: Instant::now(),
        can_next: c.IsNextEnabled()?,
        can_prev: c.IsPreviousEnabled()?,
        can_seek: c.IsPlaybackPositionEnabled()? && end > 0.0,
        sources,
    })
}

pub fn start(post: Post<Option<Track>>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("media", move || {
        let Ok(m) = Manager::RequestAsync().and_then(|a| a.join()) else { return };
        let send = own.clone();
        let _ = m.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::Sessions);
            Ok(())
        }));
        let send = own.clone();
        let _ = m.SessionsChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::Sessions);
            Ok(())
        }));
        let mut watch: Option<Watch> = None;
        // Kept only for what they hear.
        let mut _aside: Vec<Aside> = vec![];
        let mut sources = 0;
        let mut picked: Option<String> = None;
        let mut song = (String::new(), String::new(), None);
        let mut last: Option<Track> = None;
        let mut cmd = Cmd::Sessions;
        loop {
            let name = |s: &Session| s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
            if matches!(cmd, Cmd::Sessions | Cmd::Other | Cmd::Song) || watch.is_none() {
                let all: Vec<Session> = m.GetSessions().map(|v| v.into_iter().collect()).unwrap_or_default();
                let players: Vec<Player> = all.iter().map(player).collect();
                let place = |x: &Session| all.iter().position(|s| s == x).or_else(|| all.iter().position(|s| name(s) == name(x)));
                let before = watch.as_ref().and_then(|w| place(&w.session));
                let named: Vec<usize> = (0..all.len()).filter(|i| players[*i].named).collect();
                sources = named.len();
                if cmd == Cmd::Other && named.len() > 1 {
                    let at = before.and_then(|b| named.iter().position(|i| *i == b)).unwrap_or(0);
                    picked = Some(name(&all[named[(at + 1) % named.len()]]));
                }
                let wanted = picked.as_ref().and_then(|p| all.iter().position(|s| name(s) == *p));
                let current = m.GetCurrentSession().ok();
                let k = choose(&players, wanted, current.as_ref().and_then(place), before);
                let chosen = k.map(|k| all[k].clone()).or(current);
                _aside = all.iter().enumerate().filter(|(i, _)| Some(*i) != k).filter_map(|(_, s)| Aside::new(s.clone(), &own).ok()).collect();
                let same = matches!((&watch, &chosen), (Some(w), Some(c)) if w.session == *c);
                if !same {
                    watch = chosen.and_then(|c| Watch::new(c, &own).ok());
                    cmd = Cmd::Song;
                }
            }
            if let Some(w) = &watch {
                let s = &w.session;
                let _ = match cmd {
                    Cmd::Toggle => s.TryTogglePlayPauseAsync().map(|_| ()),
                    Cmd::Next => s.TrySkipNextAsync().map(|_| ()),
                    Cmd::Prev => s.TrySkipPreviousAsync().map(|_| ()),
                    Cmd::Seek(t) => s.TryChangePlaybackPositionAsync((t * TICKS) as i64).map(|_| ()),
                    _ => Ok(()),
                };
                if cmd == Cmd::Song {
                    if let Ok(p) = s.TryGetMediaPropertiesAsync().and_then(|a| a.join()) {
                        let title = p.Title().map(|t| t.to_string()).unwrap_or_default();
                        let artist = p.Artist().map(|t| t.to_string()).unwrap_or_default();
                        let new = p.Thumbnail().ok().and_then(|t| cover(&t));
                        // Keep the same picture object when nothing changed, so nothing is redrawn.
                        let keep = song.0 == title && song.1 == artist && song.2.as_deref() == new.as_ref();
                        if !keep {
                            song = (title, artist, new.map(Arc::new));
                        }
                    }
                }
            } else {
                song = Default::default();
            }
            let now = watch.as_ref().and_then(|w| read(&w.session, &song, sources).ok()).filter(|t| !t.title.is_empty());
            if now != last {
                last = now.clone();
                post(now);
            }
            cmd = match rx.recv() {
                Ok(c) => c,
                Err(_) => break,
            };
            // Players announce every change several times over.
            while cmd == Cmd::Changed {
                match rx.try_recv() {
                    Ok(c) => cmd = c,
                    Err(_) => break,
                }
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    const SONG: Player = Player { named: true, playing: true };
    const PAUSED: Player = Player { named: true, playing: false };
    const MUTE: Player = Player { named: false, playing: true };

    #[test]
    fn a_player_without_a_title_hides_nobody() {
        assert_eq!(choose(&[MUTE, SONG], None, Some(0), None), Some(1));
        assert_eq!(choose(&[MUTE, PAUSED], None, Some(0), None), Some(1));
        assert_eq!(choose(&[MUTE, PAUSED, SONG], None, Some(0), Some(1)), Some(2));
        assert_eq!(choose(&[SONG, MUTE, SONG], None, Some(1), Some(2)), Some(2));
        assert_eq!(choose(&[MUTE], None, Some(0), None), Some(0));
        assert_eq!(choose(&[], None, None, None), None);
    }
    #[test]
    fn otherwise_the_user_and_windows_decide() {
        assert_eq!(choose(&[SONG, PAUSED], None, Some(1), Some(0)), Some(1));
        assert_eq!(choose(&[SONG, PAUSED], Some(0), Some(1), None), Some(0));
        assert_eq!(choose(&[SONG, MUTE], Some(1), Some(0), None), Some(0));
    }
}
