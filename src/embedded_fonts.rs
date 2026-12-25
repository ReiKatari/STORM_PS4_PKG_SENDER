// Auto-generated offline embedded SIL OFL WOFF2 font registry (Law 30)
pub const UI_FONTS_CSS: &str = include_str!("../ui/fonts.css");

pub fn get_font(path: &str) -> Option<&'static [u8]> {
    match path {
        "/fonts/geist_0.woff2" => Some(include_bytes!("../assets/fonts/woff2/geist_0.woff2")),
        "/fonts/geist_1.woff2" => Some(include_bytes!("../assets/fonts/woff2/geist_1.woff2")),
        "/fonts/geist_2.woff2" => Some(include_bytes!("../assets/fonts/woff2/geist_2.woff2")),
        "/fonts/geist_3.woff2" => Some(include_bytes!("../assets/fonts/woff2/geist_3.woff2")),
        "/fonts/inter_0.woff2" => Some(include_bytes!("../assets/fonts/woff2/inter_0.woff2")),
        "/fonts/inter_1.woff2" => Some(include_bytes!("../assets/fonts/woff2/inter_1.woff2")),
        "/fonts/inter_2.woff2" => Some(include_bytes!("../assets/fonts/woff2/inter_2.woff2")),
        "/fonts/inter_3.woff2" => Some(include_bytes!("../assets/fonts/woff2/inter_3.woff2")),
        "/fonts/jakarta_0.woff2" => Some(include_bytes!("../assets/fonts/woff2/jakarta_0.woff2")),
        "/fonts/jakarta_1.woff2" => Some(include_bytes!("../assets/fonts/woff2/jakarta_1.woff2")),
        "/fonts/jakarta_2.woff2" => Some(include_bytes!("../assets/fonts/woff2/jakarta_2.woff2")),
        "/fonts/jetbrains_0.woff2" => Some(include_bytes!("../assets/fonts/woff2/jetbrains_0.woff2")),
        "/fonts/jetbrains_1.woff2" => Some(include_bytes!("../assets/fonts/woff2/jetbrains_1.woff2")),
        "/fonts/jetbrains_2.woff2" => Some(include_bytes!("../assets/fonts/woff2/jetbrains_2.woff2")),
        "/fonts/jetbrains_3.woff2" => Some(include_bytes!("../assets/fonts/woff2/jetbrains_3.woff2")),
        "/fonts/manrope_0.woff2" => Some(include_bytes!("../assets/fonts/woff2/manrope_0.woff2")),
        "/fonts/manrope_1.woff2" => Some(include_bytes!("../assets/fonts/woff2/manrope_1.woff2")),
        "/fonts/manrope_2.woff2" => Some(include_bytes!("../assets/fonts/woff2/manrope_2.woff2")),
        "/fonts/manrope_3.woff2" => Some(include_bytes!("../assets/fonts/woff2/manrope_3.woff2")),
        "/fonts/montserrat_0.woff2" => Some(include_bytes!("../assets/fonts/woff2/montserrat_0.woff2")),
        "/fonts/montserrat_1.woff2" => Some(include_bytes!("../assets/fonts/woff2/montserrat_1.woff2")),
        "/fonts/montserrat_2.woff2" => Some(include_bytes!("../assets/fonts/woff2/montserrat_2.woff2")),
        "/fonts/montserrat_3.woff2" => Some(include_bytes!("../assets/fonts/woff2/montserrat_3.woff2")),
        "/fonts/outfit_0.woff2" => Some(include_bytes!("../assets/fonts/woff2/outfit_0.woff2")),
        "/fonts/outfit_1.woff2" => Some(include_bytes!("../assets/fonts/woff2/outfit_1.woff2")),
        "/fonts/rajdhani_0.woff2" => Some(include_bytes!("../assets/fonts/woff2/rajdhani_0.woff2")),
        "/fonts/rajdhani_1.woff2" => Some(include_bytes!("../assets/fonts/woff2/rajdhani_1.woff2")),
        "/fonts/rajdhani_2.woff2" => Some(include_bytes!("../assets/fonts/woff2/rajdhani_2.woff2")),
        "/fonts/rajdhani_3.woff2" => Some(include_bytes!("../assets/fonts/woff2/rajdhani_3.woff2")),
        "/fonts/rajdhani_4.woff2" => Some(include_bytes!("../assets/fonts/woff2/rajdhani_4.woff2")),
        "/fonts/rajdhani_5.woff2" => Some(include_bytes!("../assets/fonts/woff2/rajdhani_5.woff2")),
        "/fonts/rubik_0.woff2" => Some(include_bytes!("../assets/fonts/woff2/rubik_0.woff2")),
        "/fonts/rubik_1.woff2" => Some(include_bytes!("../assets/fonts/woff2/rubik_1.woff2")),
        "/fonts/rubik_2.woff2" => Some(include_bytes!("../assets/fonts/woff2/rubik_2.woff2")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_nine_web_fonts_are_embedded_as_valid_woff2() {
        let expected_families = [
            "Inter",
            "Plus Jakarta Sans",
            "Geist",
            "Manrope",
            "Outfit",
            "Montserrat",
            "Rubik",
            "Rajdhani",
            "JetBrains Mono",
        ];
        for fam in expected_families {
            assert!(
                UI_FONTS_CSS.contains(&format!("font-family: '{fam}'"))
                    || UI_FONTS_CSS.contains(&format!("font-family: \"{fam}\"")),
                "Missing @font-face for {fam}"
            );
        }
        let sample_paths = ["/fonts/geist_0.woff2", "/fonts/geist_1.woff2", "/fonts/geist_2.woff2", "/fonts/geist_3.woff2", "/fonts/inter_0.woff2", "/fonts/inter_1.woff2", "/fonts/inter_2.woff2", "/fonts/inter_3.woff2", "/fonts/jakarta_0.woff2", "/fonts/jakarta_1.woff2", "/fonts/jakarta_2.woff2", "/fonts/jetbrains_0.woff2", "/fonts/jetbrains_1.woff2", "/fonts/jetbrains_2.woff2", "/fonts/jetbrains_3.woff2", "/fonts/manrope_0.woff2", "/fonts/manrope_1.woff2", "/fonts/manrope_2.woff2", "/fonts/manrope_3.woff2", "/fonts/montserrat_0.woff2", "/fonts/montserrat_1.woff2", "/fonts/montserrat_2.woff2", "/fonts/montserrat_3.woff2", "/fonts/outfit_0.woff2", "/fonts/outfit_1.woff2", "/fonts/rajdhani_0.woff2", "/fonts/rajdhani_1.woff2", "/fonts/rajdhani_2.woff2", "/fonts/rajdhani_3.woff2", "/fonts/rajdhani_4.woff2", "/fonts/rajdhani_5.woff2", "/fonts/rubik_0.woff2", "/fonts/rubik_1.woff2", "/fonts/rubik_2.woff2"];
        for p in sample_paths {
            let bytes = get_font(p).expect("embedded font bytes");
            assert!(bytes.len() > 1000 && &bytes[..4] == b"wOF2", "Bad WOFF2 for {p}");
        }
    }
}
