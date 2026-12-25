//! Temperatures other programs measure. Windows itself does not tell how warm the processor is.

/// What HWiNFO reports of one of its sensors: the label, and the value as it shows it.
pub type Reading = (String, String);

/// Which of its readings is the processor as a whole, best first: AMD's own number, then Intel's.
const CPU: [&str; 6] = ["cpu (tctl/tdie)", "cpu (tctl)", "cpu (tdie)", "cpu package", "cpu die (average)", "core max"];

/// Degrees Celsius out of “52.3 °C” or “126,1 °F”. Anything else is no temperature.
pub fn degrees(s: &str) -> Option<f32> {
    let s = s.trim();
    let end = s.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '-'))).unwrap_or(s.len());
    let v: f32 = s[..end].replace(',', ".").parse().ok()?;
    let c = match s[end..].trim().trim_start_matches(|c: char| !c.is_ascii_alphabetic()) {
        "C" => v,
        "F" => (v - 32.0) / 1.8,
        _ => return None,
    };
    (1.0..130.0).contains(&c).then_some(c)
}

/// The place of the processor's temperature among all the readings.
pub fn cpu(all: &[Reading]) -> Option<usize> {
    CPU.iter().find_map(|name| all.iter().position(|(label, value)| label.trim().eq_ignore_ascii_case(name) && degrees(value).is_some()))
}

/// “Ryzen 5 5600X” out of “AMD Ryzen 5 5600X 6-Core Processor”.
pub fn processor(full: &str) -> String {
    let s = full.replace("(R)", "").replace("(TM)", "");
    let s = s.split(" @").next().unwrap_or_default().split(" with ").next().unwrap_or_default();
    let s = s.split_once("Gen ").map_or(s, |(_, rest)| rest);
    s.split_whitespace().filter(|w| !matches!(*w, "AMD" | "Intel" | "CPU" | "Processor") && !w.ends_with("-Core")).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortens_processors() {
        assert_eq!(processor("AMD Ryzen 5 5600X 6-Core Processor             "), "Ryzen 5 5600X");
        assert_eq!(processor("AMD Ryzen 7 7840U with Radeon 780M Graphics"), "Ryzen 7 7840U");
        assert_eq!(processor("Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz"), "Core i7-9700K");
        assert_eq!(processor("13th Gen Intel(R) Core(TM) i5-13600K"), "Core i5-13600K");
        assert_eq!(processor(""), "");
    }

    #[test]
    fn reads_degrees() {
        assert_eq!(degrees("52.5 °C"), Some(52.5));
        assert_eq!(degrees("52,5 °C"), Some(52.5));
        // Whatever became of the sign on the way.
        assert_eq!(degrees("52.5 \u{fffd}C"), Some(52.5));
        assert!((degrees("212.0 °F").unwrap() - 100.0).abs() < 0.01);
        for wrong in ["", "°C", "52.5", "1.25 V", "4,475 MHz", "0.0 °C", "255.0 °C", "Yes"] {
            assert_eq!(degrees(wrong), None, "{wrong}");
        }
    }
    #[test]
    fn finds_the_processor() {
        let r = |l: &str, v: &str| (l.to_string(), v.to_string());
        let all = [r("GPU Temperature", "56.0 °C"), r("CPU Die (average)", "48.0 °C"), r("CPU (Tctl/Tdie)", "52.0 °C")];
        assert_eq!(cpu(&all), Some(2));
        assert_eq!(cpu(&all[..2]), Some(1));
        assert_eq!(cpu(&all[..1]), None);
        assert_eq!(cpu(&[r("CPU Package", "35.2 W")]), None);
    }
}
