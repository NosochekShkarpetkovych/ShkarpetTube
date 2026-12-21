//! Interface language, independent of the language requested from YouTube.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::{Display, Write};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub enum AppLanguage {
    #[default]
    #[serde(rename = "en")]
    English,
    #[serde(rename = "es-419")]
    SpanishLatinAmerica,
    #[serde(rename = "ru")]
    Russian,
    #[serde(rename = "fr")]
    French,
    #[serde(rename = "az")]
    Azerbaijani,
    #[serde(rename = "uk")]
    Ukrainian,
    #[serde(rename = "kk")]
    Kazakh,
    #[serde(rename = "de")]
    German,
    #[serde(rename = "tr")]
    Turkish,
    #[serde(rename = "vi")]
    Vietnamese,
    #[serde(rename = "ja")]
    Japanese,
    #[serde(rename = "zh-CN")]
    ChineseSimplified,
    #[serde(rename = "zh-TW")]
    ChineseTraditional,
    #[serde(rename = "ar")]
    Arabic,
    #[serde(rename = "pl")]
    Polish,
    #[serde(rename = "pt")]
    PortugueseBrazil,
}

impl AppLanguage {
    // Ordered by the Ukrainian names of the languages, not by their native-script labels.
    pub const OPTIONS: &[(Self, &str)] = &[
        (Self::Azerbaijani, "Azərbaycanca"),
        (Self::English, "English"),
        (Self::Arabic, "العربية"),
        (Self::Vietnamese, "Tiếng Việt"),
        (Self::SpanishLatinAmerica, "Español (Latinoamérica)"),
        (Self::Kazakh, "Қазақша"),
        (Self::ChineseSimplified, "简体中文"),
        (Self::ChineseTraditional, "繁體中文"),
        (Self::German, "Deutsch"),
        (Self::Polish, "Polski"),
        (Self::PortugueseBrazil, "Português (Brasil)"),
        (Self::Russian, "Русский"),
        (Self::Turkish, "Türkçe"),
        (Self::Ukrainian, "Українська"),
        (Self::French, "Français"),
        (Self::Japanese, "日本語"),
    ];

    /// Russian is retained in the catalog for compatibility with saved settings,
    /// but is intentionally unavailable in the language picker.
    pub fn is_selectable(self) -> bool {
        self != Self::Russian
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::SpanishLatinAmerica => "es-419",
            Self::Arabic => "ar",
            Self::Russian => "ru",
            Self::French => "fr",
            Self::Azerbaijani => "az",
            Self::Ukrainian => "uk",
            Self::Kazakh => "kk",
            Self::German => "de",
            Self::Turkish => "tr",
            Self::Vietnamese => "vi",
            Self::Japanese => "ja",
            Self::ChineseSimplified => "zh-CN",
            Self::ChineseTraditional => "zh-TW",
            Self::Polish => "pl",
            Self::PortugueseBrazil => "pt",
        }
    }

    fn catalog(self) -> Option<&'static Catalog> {
        static ES_419: Catalog = Catalog::new(include_str!("i18n/locales/es-419.json"));
        static AR: Catalog = Catalog::new(include_str!("i18n/locales/ar.json"));
        static RU: Catalog = Catalog::new(include_str!("i18n/locales/ru.json"));
        static FR: Catalog = Catalog::new(include_str!("i18n/locales/fr.json"));
        static AZ: Catalog = Catalog::new(include_str!("i18n/locales/az.json"));
        static UK: Catalog = Catalog::new(include_str!("i18n/locales/uk.json"));
        static KK: Catalog = Catalog::new(include_str!("i18n/locales/kk.json"));
        static DE: Catalog = Catalog::new(include_str!("i18n/locales/de.json"));
        static TR: Catalog = Catalog::new(include_str!("i18n/locales/tr.json"));
        static VI: Catalog = Catalog::new(include_str!("i18n/locales/vi.json"));
        static JA: Catalog = Catalog::new(include_str!("i18n/locales/ja.json"));
        static ZH_CN: Catalog = Catalog::new(include_str!("i18n/locales/zh-CN.json"));
        static ZH_TW: Catalog = Catalog::new(include_str!("i18n/locales/zh-TW.json"));
        static PL: Catalog = Catalog::new(include_str!("i18n/locales/pl.json"));
        static PT_BR: Catalog = Catalog::new(include_str!("i18n/locales/pt.json"));

        Some(match self {
            Self::English => return None,
            Self::SpanishLatinAmerica => &ES_419,
            Self::Arabic => &AR,
            Self::Russian => &RU,
            Self::French => &FR,
            Self::Azerbaijani => &AZ,
            Self::Ukrainian => &UK,
            Self::Kazakh => &KK,
            Self::German => &DE,
            Self::Turkish => &TR,
            Self::Vietnamese => &VI,
            Self::Japanese => &JA,
            Self::ChineseSimplified => &ZH_CN,
            Self::ChineseTraditional => &ZH_TW,
            Self::Polish => &PL,
            Self::PortugueseBrazil => &PT_BR,
        })
    }

    fn special_translation(self, source: &str) -> Option<&'static str> {
        Some(match (self, source) {
            (Self::Arabic, "Translate to Ukrainian") => "ترجمة إلى الأوكرانية",
            (Self::Arabic, "Show original") => "عرض الأصل",
            (Self::Arabic, "Show translation") => "عرض الترجمة",
            (Self::Arabic, "Translating…") => "جارٍ الترجمة…",
            (Self::Arabic, "Could not translate this comment") => "تعذرت ترجمة هذا التعليق",
            (Self::Azerbaijani, "Translate to Ukrainian") => "Ukrayna dilinə tərcümə et",
            (Self::Azerbaijani, "Show original") => "Orijinalı göstər",
            (Self::Azerbaijani, "Show translation") => "Tərcüməni göstər",
            (Self::Azerbaijani, "Translating…") => "Tərcümə edilir…",
            (Self::Azerbaijani, "Could not translate this comment") => "Bu şərhi tərcümə etmək mümkün olmadı",
            (Self::German, "Translate to Ukrainian") => "Ins Ukrainische übersetzen",
            (Self::German, "Show original") => "Original anzeigen",
            (Self::German, "Show translation") => "Übersetzung anzeigen",
            (Self::German, "Translating…") => "Wird übersetzt…",
            (Self::German, "Could not translate this comment") => "Dieser Kommentar konnte nicht übersetzt werden",
            (Self::SpanishLatinAmerica, "Translate to Ukrainian") => "Traducir al ucraniano",
            (Self::SpanishLatinAmerica, "Show original") => "Mostrar original",
            (Self::SpanishLatinAmerica, "Show translation") => "Mostrar traducción",
            (Self::SpanishLatinAmerica, "Translating…") => "Traduciendo…",
            (Self::SpanishLatinAmerica, "Could not translate this comment") => "No se pudo traducir este comentario",
            (Self::French, "Translate to Ukrainian") => "Traduire en ukrainien",
            (Self::French, "Show original") => "Afficher l’original",
            (Self::French, "Show translation") => "Afficher la traduction",
            (Self::French, "Translating…") => "Traduction en cours…",
            (Self::French, "Could not translate this comment") => "Impossible de traduire ce commentaire",
            (Self::Japanese, "Translate to Ukrainian") => "ウクライナ語に翻訳",
            (Self::Japanese, "Show original") => "原文を表示",
            (Self::Japanese, "Show translation") => "翻訳を表示",
            (Self::Japanese, "Translating…") => "翻訳中…",
            (Self::Japanese, "Could not translate this comment") => "このコメントを翻訳できませんでした",
            (Self::Kazakh, "Translate to Ukrainian") => "Украин тіліне аудару",
            (Self::Kazakh, "Show original") => "Түпнұсқаны көрсету",
            (Self::Kazakh, "Show translation") => "Аударманы көрсету",
            (Self::Kazakh, "Translating…") => "Аударылуда…",
            (Self::Kazakh, "Could not translate this comment") => "Бұл пікірді аудару мүмкін болмады",
            (Self::Polish, "Translate to Ukrainian") => "Przetłumacz na ukraiński",
            (Self::Polish, "Show original") => "Pokaż oryginał",
            (Self::Polish, "Show translation") => "Pokaż tłumaczenie",
            (Self::Polish, "Translating…") => "Tłumaczenie…",
            (Self::Polish, "Could not translate this comment") => "Nie udało się przetłumaczyć tego komentarza",
            (Self::PortugueseBrazil, "Translate to Ukrainian") => "Traduzir para ucraniano",
            (Self::PortugueseBrazil, "Show original") => "Mostrar original",
            (Self::PortugueseBrazil, "Show translation") => "Mostrar tradução",
            (Self::PortugueseBrazil, "Translating…") => "Traduzindo…",
            (Self::PortugueseBrazil, "Could not translate this comment") => "Não foi possível traduzir este comentário",
            (Self::Russian, "Translate to Ukrainian") => "Перевести на украинский",
            (Self::Russian, "Show original") => "Показать оригинал",
            (Self::Russian, "Show translation") => "Показать перевод",
            (Self::Russian, "Translating…") => "Перевод…",
            (Self::Russian, "Could not translate this comment") => "Не удалось перевести этот комментарий",
            (Self::Turkish, "Translate to Ukrainian") => "Ukraynacaya çevir",
            (Self::Turkish, "Show original") => "Orijinali göster",
            (Self::Turkish, "Show translation") => "Çeviriyi göster",
            (Self::Turkish, "Translating…") => "Çevriliyor…",
            (Self::Turkish, "Could not translate this comment") => "Bu yorum çevrilemedi",
            (Self::Ukrainian, "Translate to Ukrainian") => "Перекласти українською",
            (Self::Ukrainian, "Show original") => "Показати оригінал",
            (Self::Ukrainian, "Show translation") => "Показати переклад",
            (Self::Ukrainian, "Translating…") => "Перекладаємо…",
            (Self::Ukrainian, "Could not translate this comment") => "Не вдалося перекласти цей коментар",
            (Self::Vietnamese, "Translate to Ukrainian") => "Dịch sang tiếng Ukraina",
            (Self::Vietnamese, "Show original") => "Hiện bản gốc",
            (Self::Vietnamese, "Show translation") => "Hiện bản dịch",
            (Self::Vietnamese, "Translating…") => "Đang dịch…",
            (Self::Vietnamese, "Could not translate this comment") => "Không thể dịch bình luận này",
            (Self::ChineseSimplified, "Translate to Ukrainian") => "翻译成乌克兰语",
            (Self::ChineseSimplified, "Show original") => "显示原文",
            (Self::ChineseSimplified, "Show translation") => "显示译文",
            (Self::ChineseSimplified, "Translating…") => "正在翻译…",
            (Self::ChineseSimplified, "Could not translate this comment") => "无法翻译此评论",
            (Self::ChineseTraditional, "Translate to Ukrainian") => "翻譯成烏克蘭語",
            (Self::ChineseTraditional, "Show original") => "顯示原文",
            (Self::ChineseTraditional, "Show translation") => "顯示譯文",
            (Self::ChineseTraditional, "Translating…") => "正在翻譯…",
            (Self::ChineseTraditional, "Could not translate this comment") => "無法翻譯這則留言",
            (Self::Arabic, "That's all for now. Take a little break from YouTube.") => "هذا كل شيء الآن. خذ استراحة قصيرة من YouTube.",
            (Self::Azerbaijani, "That's all for now. Take a little break from YouTube.") => "Hələlik bu qədər. YouTube-dan bir az fasilə ver.",
            (Self::German, "That's all for now. Take a little break from YouTube.") => "Das war's erst einmal. Mach eine kleine YouTube-Pause.",
            (Self::SpanishLatinAmerica, "That's all for now. Take a little break from YouTube.") => "Eso es todo por ahora. Tómate un pequeño descanso de YouTube.",
            (Self::French, "That's all for now. Take a little break from YouTube.") => "C’est tout pour le moment. Fais une petite pause de YouTube.",
            (Self::Japanese, "That's all for now. Take a little break from YouTube.") => "今はここまでです。YouTubeを少し休憩しましょう。",
            (Self::Kazakh, "That's all for now. Take a little break from YouTube.") => "Әзірге осы. YouTube-тен аздап үзіліс жаса.",
            (Self::Polish, "That's all for now. Take a little break from YouTube.") => "Na razie to wszystko. Zrób sobie krótką przerwę od YouTube.",
            (Self::PortugueseBrazil, "That's all for now. Take a little break from YouTube.") => "Por enquanto, é só. Faça uma pequena pausa do YouTube.",
            (Self::Russian, "That's all for now. Take a little break from YouTube.") => "На этом пока всё. Сделайте небольшой перерыв от YouTube.",
            (Self::Turkish, "That's all for now. Take a little break from YouTube.") => "Şimdilik bu kadar. YouTube'a biraz ara ver.",
            (Self::Ukrainian, "That's all for now. Take a little break from YouTube.") => "Поки це все. Зроби невеличку перерву від YouTube.",
            (Self::Vietnamese, "That's all for now. Take a little break from YouTube.") => "Tạm thời đến đây thôi. Hãy nghỉ YouTube một chút.",
            (Self::ChineseSimplified, "That's all for now. Take a little break from YouTube.") => "暂时就到这里。休息一下，暂时离开 YouTube 吧。",
            (Self::ChineseTraditional, "That's all for now. Take a little break from YouTube.") => "目前就到這裡。休息一下，暫時離開 YouTube 吧。",
            _ => return None,
        })
    }

    fn translate(self, source: &str) -> &str {
        self.special_translation(source)
            .or_else(|| self.catalog().and_then(|catalog| catalog.messages().get(source)).map(String::as_str))
            .unwrap_or(source)
    }
}

struct Catalog {
    source: &'static str,
    messages: OnceLock<HashMap<String, String>>,
}

impl Catalog {
    const fn new(source: &'static str) -> Self {
        Self {
            source,
            messages: OnceLock::new(),
        }
    }

    fn messages(&self) -> &HashMap<String, String> {
        self.messages.get_or_init(|| {
            serde_json::from_str(self.source).expect("valid embedded interface catalog")
        })
    }
}

pub fn language() -> AppLanguage {
    crate::store::settings_snapshot().app_language
}

pub fn t(source: &str) -> &str {
    language().translate(source)
}

pub fn apply_component_locale() {
    gpui_kit::component::set_locale(language().code());
}

pub fn format(source: &str, args: &[&dyn Display]) -> String {
    format_for(language(), source, args)
}

/// Format a translated message for an explicit interface language.
pub fn format_for(language: AppLanguage, source: &str, args: &[&dyn Display]) -> String {
    format_template(language.translate(source), args)
}

fn format_template(template: &str, args: &[&dyn Display]) -> String {
    let mut message = String::with_capacity(template.len());
    let mut rest = template;
    while let Some((prefix, field_and_tail)) = rest.split_once('{') {
        let Some((field, tail)) = field_and_tail.split_once('}') else {
            break;
        };
        message.push_str(prefix);
        if let Some(value) = field
            .parse::<usize>()
            .ok()
            .and_then(|index| args.get(index))
        {
            write!(message, "{value}").expect("writing to a string");
        } else {
            message.push('{');
            message.push_str(field);
            message.push('}');
        }
        rest = tail;
    }
    message.push_str(rest);
    message
}

// Catalogs can reorder arguments. Apply Rust's numeric formats at the call site.
macro_rules! tf {
    ($source:expr $(, $arg:expr)* $(,)?) => {
        $crate::i18n::format($source, &[$(&($arg) as &dyn std::fmt::Display),*])
    };
}

pub(crate) use tf;

#[cfg(test)]
mod tests {
    use super::{AppLanguage, format_template};
    use crate::store::Settings;

    #[test]
    fn russian_is_not_selectable_and_options_follow_ukrainian_alphabet_order() {
        assert!(!AppLanguage::Russian.is_selectable());
        assert!(AppLanguage::Ukrainian.is_selectable());
        let codes: Vec<_> = AppLanguage::OPTIONS.iter().map(|(language, _)| language.code()).collect();
        assert_eq!(
            codes,
            ["az", "en", "ar", "vi", "es-419", "kk", "zh-CN", "zh-TW", "de", "pl", "pt", "ru", "tr", "uk", "fr", "ja"]
        );
    }

    #[test]
    fn old_settings_keep_the_interface_in_english() {
        let settings: Settings = serde_json::from_str(r#"{"language":"ru"}"#).unwrap();
        assert_eq!(settings.app_language, AppLanguage::English);
        assert_eq!(settings.language, "ru");
    }

    #[test]
    fn russian_interface_round_trips_independently() {
        let settings: Settings =
            serde_json::from_str(r#"{"app_language":"ru","language":"en"}"#).unwrap();
        assert_eq!(settings.app_language, AppLanguage::Russian);
        assert_eq!(settings.language, "en");
        assert_eq!(
            serde_json::to_value(settings).unwrap()["app_language"],
            "ru"
        );
    }

    #[test]
    fn watch_comment_translation_controls_are_localized() {
        assert_eq!(AppLanguage::Ukrainian.translate("Translate to Ukrainian"), "Перекласти українською");
        assert_eq!(AppLanguage::Ukrainian.translate("Show original"), "Показати оригінал");
        assert_eq!(AppLanguage::Ukrainian.translate("Show translation"), "Показати переклад");
        assert_eq!(AppLanguage::Ukrainian.translate("Translating…"), "Перекладаємо…");
        assert_eq!(AppLanguage::Ukrainian.translate("Could not translate this comment"), "Не вдалося перекласти цей коментар");
        assert_eq!(AppLanguage::Ukrainian.translate("That's all for now. Take a little break from YouTube."), "Поки це все. Зроби невеличку перерву від YouTube.");
        for language in AppLanguage::OPTIONS.iter().map(|(language, _)| *language) {
            for source in ["Translate to Ukrainian", "Show original", "Show translation", "Translating…", "Could not translate this comment"] {
                assert!(!language.translate(source).trim().is_empty());
            }
        }
    }

    #[test]
    fn falls_back_to_the_source_text() {
        assert_eq!(AppLanguage::English.translate("Settings"), "Settings");
        assert_eq!(AppLanguage::Russian.translate("Settings"), "Настройки");
        assert_eq!(
            AppLanguage::Russian.translate("An untranslated label"),
            "An untranslated label"
        );
    }

    #[test]
    fn every_language_has_the_same_messages_and_arguments() {
        let reference = AppLanguage::Russian.catalog().unwrap().messages();
        let placeholders = |text: &str| {
            let mut slots: Vec<_> = text
                .split('{')
                .skip(1)
                .filter_map(|part| part.split_once('}'))
                .filter_map(|(field, _)| field.parse::<usize>().ok())
                .collect();
            slots.sort_unstable();
            slots
        };
        for &(language, _) in AppLanguage::OPTIONS {
            let saved = serde_json::to_value(language).unwrap();
            assert_eq!(saved, language.code());
            assert_eq!(
                serde_json::from_value::<AppLanguage>(saved).unwrap(),
                language
            );
            let Some(catalog) = language.catalog() else {
                continue;
            };
            let messages = catalog.messages();
            assert_eq!(messages.len(), reference.len(), "{}", language.code());
            for source in reference.keys() {
                assert!(!source.contains("Stream Tube"), "{} has a stale legacy product name in its catalog: {source}", language.code());
                let translated = &messages[source];
                assert!(
                    !translated.trim().is_empty(),
                    "{}: {source}",
                    language.code()
                );
                assert!(!translated.contains("Stream Tube"), "{} has stale product branding in {source}", language.code());
                assert_eq!(
                    placeholders(translated),
                    placeholders(source),
                    "{}: {source}",
                    language.code()
                );
            }
        }
    }

    #[test]
    fn formatting_can_reorder_arguments_without_interpreting_inserted_text() {
        assert_eq!(
            format_template("{1} / {0}", &[&"title {1}", &42]),
            "42 / title {1}"
        );
        assert_eq!(
            format_template("{0}%", &[&format_args!("{:.1}", 1.24)]),
            "1.2%"
        );
    }

    #[test]
    fn arabic_interface_round_trips_and_translates() {
        let settings: Settings =
            serde_json::from_str(r#"{"app_language":"ar","language":"en"}"#).unwrap();
        assert_eq!(settings.app_language, AppLanguage::Arabic);
        assert_eq!(
            serde_json::to_value(settings).unwrap()["app_language"],
            "ar"
        );
        assert_eq!(AppLanguage::Arabic.translate("Settings"), "الإعدادات");
        assert_eq!(AppLanguage::Arabic.translate("Home"), "الصفحة الرئيسية");
        assert_eq!(AppLanguage::Arabic.translate("Subscribe"), "اشتراك");
    }

    #[test]
    fn portuguese_brazil_interface_round_trips_and_translates() {
        let settings: Settings =
            serde_json::from_str(r#"{"app_language":"pt","language":"en"}"#).unwrap();
        assert_eq!(settings.app_language, AppLanguage::PortugueseBrazil);
        assert_eq!(serde_json::to_value(settings).unwrap()["app_language"], "pt");
        assert_eq!(AppLanguage::PortugueseBrazil.translate("Settings"), "Configurações");
        assert_eq!(AppLanguage::PortugueseBrazil.translate("Home"), "Início");
        assert_eq!(AppLanguage::PortugueseBrazil.translate("Subscribe"), "Inscrever-se");
    }
    #[test]
    fn german_about_uses_shkarpettube_brand() {
        assert_eq!(AppLanguage::German.translate("About"), "Über ShkarpetTube");
    }

    #[test]
    fn ukrainian_channel_and_feed_terms_are_contextual() {
        assert_eq!(AppLanguage::Ukrainian.translate("Hide Shorts"), "Приховати Shorts");
        assert_eq!(AppLanguage::Ukrainian.translate("Comments"), "Коментарі");
        assert_eq!(AppLanguage::Ukrainian.translate("Logo"), "Логотип");
        assert_eq!(AppLanguage::Ukrainian.translate("This hasn't started yet."), "Це ще не почалося.");
        assert_eq!(AppLanguage::Ukrainian.translate("Channel blocked. Manage in Settings → Content filters"), "Канал заблоковано. Керувати цим можна в розділі «Налаштування → Фільтри вмісту».");
        assert_eq!(AppLanguage::Ukrainian.translate("Takes effect after restart"), "Набуває чинності після перезапуску.");
        assert_eq!(AppLanguage::Ukrainian.translate("Check for updates at startup"), "Перевіряти наявність оновлень під час запуску.");
        assert_eq!(AppLanguage::Ukrainian.translate("Maximum resolution to start videos at. Above 4K, videos are scaled down to 4K"), "Максимальна роздільна здатність для відтворення. Якщо відео має роздільну здатність понад 4K, її буде зменшено до 4K.");
        assert_eq!(AppLanguage::Ukrainian.translate("Shorts: play next automatically"), "Автоматично відтворювати наступне відео Shorts");
        assert_eq!(AppLanguage::Ukrainian.translate("YouTube-style Shorts layout"), "Компонування Shorts у стилі YouTube");
        assert_eq!(AppLanguage::Ukrainian.translate("Place the up/down Short buttons on the far right edge"), "Розміщувати кнопки переходу між відео Shorts біля самого правого краю.");
        assert_eq!(AppLanguage::Ukrainian.translate("Muted preview when the pointer rests on a thumbnail"), "Беззвучний попередній перегляд під час наведення вказівника на мініатюру.");
        assert_eq!(AppLanguage::Ukrainian.translate("Search history"), "Історія пошуку");
        assert_eq!(AppLanguage::Ukrainian.translate("Search history cleared"), "Історію пошуку очищено.");
        assert_eq!(AppLanguage::Ukrainian.translate("libmpv-2.dll is missing. Extract the entire ShkarpetTube Windows ZIP before opening streamtube.exe, or use the Windows installer."), "Файл libmpv-2.dll не знайдено. Повністю розпакуйте ZIP-архів ShkarpetTube для Windows перед запуском streamtube.exe або скористайтеся інсталятором Windows.");
        assert_eq!(AppLanguage::Ukrainian.translate("Removed from watch history"), "Вилучено з історії переглядів");
        assert_eq!(AppLanguage::Ukrainian.translate("Your watch history is empty"), "Ваша історія переглядів порожня.");
        assert_eq!(AppLanguage::Ukrainian.translate("All watch history on this device and resume positions will be deleted."), "Усю історію переглядів на цьому пристрої та всі позиції відтворення буде видалено.");
        assert_eq!(AppLanguage::Ukrainian.translate("Your YouTube watch history is empty"), "Ваша історія переглядів YouTube порожня.");
        assert_eq!(AppLanguage::Ukrainian.translate("yt-dlp not found"), "yt-dlp не знайдено");
        assert_eq!(AppLanguage::Ukrainian.translate("Saved to library"), "Додано до бібліотеки");
        assert_eq!(AppLanguage::Ukrainian.translate("Removed from library"), "Вилучено з бібліотеки");
        assert_eq!(AppLanguage::Ukrainian.translate("Remove watched videos?"), "Вилучити переглянуті відео?");
        assert_eq!(AppLanguage::Ukrainian.translate("No watched videos in {0}"), "У плейлисті «{0}» немає переглянутих відео.");
        assert_eq!(AppLanguage::Ukrainian.translate("The watched video will be removed from {0}."), "Переглянуте відео буде вилучено з плейлиста «{0}».");
        assert_eq!(AppLanguage::Ukrainian.translate("{0} watched videos will be removed from {1}."), "Із плейлиста «{1}» буде вилучено {0} переглянутих відео.");
        assert_eq!(AppLanguage::Ukrainian.translate("Removed watched video"), "Переглянуте відео вилучено.");
        assert_eq!(AppLanguage::Ukrainian.translate("Mark A (start)"), "Позначити A (початок)");
        assert_eq!(AppLanguage::Ukrainian.translate("Mark B (end)"), "Позначити B (кінець)");
        assert_eq!(AppLanguage::Ukrainian.translate("Clear A-B repeat"), "Скинути повтор A–B");
        assert_eq!(AppLanguage::Ukrainian.translate("Muted"), "Без звуку");
        assert_eq!(AppLanguage::Ukrainian.translate("Accounts"), "Облікові записи");
        assert_eq!(AppLanguage::Ukrainian.translate("Video information is still loading"), "Інформація про відео ще завантажується");
        assert_eq!(AppLanguage::Ukrainian.translate("Move up"), "Перемістити вище");
        assert_eq!(AppLanguage::Ukrainian.translate("Move down"), "Перемістити нижче");
        assert_eq!(AppLanguage::Ukrainian.translate("Loop playlist"), "Повторювати плейлист");
        assert_eq!(AppLanguage::Ukrainian.translate("New SponsorBlock ID created"), "Створено новий ідентифікатор SponsorBlock");
        assert_eq!(AppLanguage::Ukrainian.translate("yt-dlp (all qualities, SponsorBlock chapters)"), "yt-dlp (усі якості, розділи SponsorBlock)");
        assert_eq!(AppLanguage::Ukrainian.translate("Avoids YouTube's “confirm you're not a bot” check on flagged IPv6 networks"), "Допомагає уникнути перевірки YouTube «підтвердьте, що ви не бот», якщо YouTube обмежує запити з вашої IPv6-мережі.");
        assert_eq!(AppLanguage::Ukrainian.translate("Use cookies"), "Використовувати файли cookie");
        assert_eq!(AppLanguage::Ukrainian.translate("DeArrow titles"), "Заголовки DeArrow");
        assert_eq!(AppLanguage::Ukrainian.translate("DeArrow thumbnails"), "Мініатюри DeArrow");
        assert_eq!(AppLanguage::Ukrainian.translate("Hide live streams"), "Приховати прямі трансляції");
        assert_eq!(AppLanguage::Ukrainian.translate("Channel views"), "Перегляди каналу");
        assert_eq!(AppLanguage::Ukrainian.translate("Country"), "Країна");
        assert_eq!(AppLanguage::Ukrainian.translate("Joined"), "На YouTube з");
        assert_eq!(AppLanguage::Ukrainian.translate("Features"), "Можливості");
        assert_eq!(AppLanguage::Ukrainian.translate("Minimize to tray"), "Згортати в трей");
        assert_eq!(AppLanguage::Ukrainian.translate("Keep ShkarpetTube open in the Windows notification area when you minimize or close it"), "Залишати ShkarpetTube запущеним у системному треї Windows під час згортання або закриття вікна.");
        assert_eq!(AppLanguage::Ukrainian.translate("Home feed cache"), "Кеш головної сторінки");
        assert_eq!(AppLanguage::Ukrainian.translate("Reuse a fresh Home feed for 45 minutes; manual refresh bypasses the cache."), "Повторно використовувати свіжу стрічку головної сторінки протягом 45 хвилин; ручне оновлення оминає кеш.");
        assert_eq!(AppLanguage::Ukrainian.translate("Image memory"), "Пам’ять зображень");
        assert_eq!(AppLanguage::Ukrainian.translate("Image downloads, cached thumbnails and animated frames have strict memory limits."), "Завантаження зображень, кешовані мініатюри й кадри анімації мають суворі обмеження пам’яті.");
        assert_eq!(AppLanguage::Ukrainian.translate("Recent changes"), "Останні зміни");
        assert_eq!(AppLanguage::Ukrainian.translate("StopRU, Quick Comments, bounded playlist and image memory, Home and tab caching, richer channel pages, and safer updates."), "StopRU, швидкі коментарі, обмеження пам’яті плейлистів і зображень, кеш головної сторінки та вкладок, розширені сторінки каналів і безпечніші оновлення.");
        assert_eq!(AppLanguage::Ukrainian.translate("Build"), "Збірка");
        assert_eq!(AppLanguage::Ukrainian.translate("Quick Comments"), "Швидкі коментарі");
        assert_eq!(AppLanguage::Ukrainian.translate("Playlist memory"), "Пам’ять плейлистів");
        assert_eq!(AppLanguage::Ukrainian.translate("ShkarpetTube {0} is the latest version"), "У вас уже найновіша версія ShkarpetTube ({0}).");
        assert_eq!(AppLanguage::Ukrainian.translate("No published releases for ShkarpetTube yet"), "Для ShkarpetTube ще не опубліковано жодного релізу.");
        assert_eq!(AppLanguage::Ukrainian.translate("Move to the next Short when one ends"), "Переходити до наступного відео Shorts після завершення поточного.");
        assert_eq!(AppLanguage::Ukrainian.translate("Include Shorts in feed"), "Показувати Shorts у стрічці");
        assert_eq!(AppLanguage::Ukrainian.translate("Create new playlist"), "Створити новий плейлист");
        assert_eq!(AppLanguage::Ukrainian.translate("Chat…"), "Чат…");
        assert_eq!(AppLanguage::Ukrainian.translate("Podcasts"), "Подкасти");
        assert_eq!(AppLanguage::Ukrainian.translate("Signed in as {0}"), "Ви ввійшли як {0}");
        assert_eq!(AppLanguage::Ukrainian.translate("ShkarpetTube restarts by itself when it's done."), "Після завершення ShkarpetTube перезапуститься автоматично.");
        assert_eq!(AppLanguage::Ukrainian.translate("A at {0}. Mark B to repeat."), "Початок A: {0}. Позначте B, щоб повторювати фрагмент.");
        assert_eq!(AppLanguage::Ukrainian.translate("Comments: {0}"), "Коментарі: {0}");
        assert_eq!(AppLanguage::Ukrainian.translate("Search results limit reached"), "Досягнуто ліміту результатів пошуку");
        assert_eq!(AppLanguage::Ukrainian.translate("Playing in {0}. Keep ShkarpetTube open while it plays"), "Відтворюється у {0}. Не закривайте ShkarpetTube, поки триває відтворення.");
    }

}
