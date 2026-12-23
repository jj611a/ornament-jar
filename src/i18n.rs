//! English and Arabic UI text, and the shaping that makes Arabic display
//! correctly with a plain glyph renderer.
//!
//! The renderer draws one glyph per character, left to right. Arabic needs
//! two things it cannot do: joining (each letter takes an initial, medial,
//! final or isolated form) and right-to-left order. [`shape`] does both:
//! `ar-reshaper` picks the presentation form of every letter, then the
//! Unicode bidi algorithm reorders the line into visual order. Numbers keep
//! their left-to-right order inside Arabic text.

use unicode_bidi::BidiInfo;

pub use crate::save::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum T {
    Title,
    Play,
    Continue,
    NewGame,
    Settings,
    Paused,
    Resume,
    Restart,
    Home,
    Sound,
    Music,
    Haptics,
    Language,
    On,
    Off,
    Back,
    Score,
    Best,
    Next,
    Overflowed,
    PlayAgain,
    NewBest,
    TutorialAim,
    TutorialMerge,
    GoldenStar,
    Star,
    ShowTutorial,
    LangName,
    ReviveWatch,
    ReviveLoading,
    ReviveNone,
    AdLabel,
    AdTest,
    AdReward,
    AdSkip,
    AdClose,
    ConsentTitle,
    ConsentBody,
    ConsentPersonal,
    ConsentGeneral,
    Ads,
    AdsPersonal,
    AdsGeneral,
    Tagline,
}

pub const ALL: [T; 44] = [
    T::Title,
    T::Play,
    T::Continue,
    T::NewGame,
    T::Settings,
    T::Paused,
    T::Resume,
    T::Restart,
    T::Home,
    T::Sound,
    T::Music,
    T::Haptics,
    T::Language,
    T::On,
    T::Off,
    T::Back,
    T::Score,
    T::Best,
    T::Next,
    T::Overflowed,
    T::PlayAgain,
    T::NewBest,
    T::TutorialAim,
    T::TutorialMerge,
    T::GoldenStar,
    T::Star,
    T::ShowTutorial,
    T::LangName,
    T::ReviveWatch,
    T::ReviveLoading,
    T::ReviveNone,
    T::AdLabel,
    T::AdTest,
    T::AdReward,
    T::AdSkip,
    T::AdClose,
    T::ConsentTitle,
    T::ConsentBody,
    T::ConsentPersonal,
    T::ConsentGeneral,
    T::Ads,
    T::AdsPersonal,
    T::AdsGeneral,
    T::Tagline,
];

pub fn tr(lang: Lang, t: T) -> &'static str {
    match lang {
        Lang::En => match t {
            T::Title => "Ornament Jar",
            T::Play => "Play",
            T::Continue => "Continue",
            T::NewGame => "New game",
            T::Settings => "Settings",
            T::Paused => "Paused",
            T::Resume => "Resume",
            T::Restart => "Restart",
            T::Home => "Home",
            T::Sound => "Sound effects",
            T::Music => "Music",
            T::Haptics => "Vibration",
            T::Language => "Language",
            T::On => "On",
            T::Off => "Off",
            T::Back => "Back",
            T::Score => "SCORE",
            T::Best => "BEST",
            T::Next => "NEXT",
            T::Overflowed => "The jar overflowed",
            T::PlayAgain => "Play again",
            T::NewBest => "New best!",
            T::TutorialAim => "Drag to aim, release to drop",
            T::TutorialMerge => "Two of the same merge into a bigger one",
            T::GoldenStar => "Golden star!",
            T::Star => "STAR!",
            T::ShowTutorial => "Show tutorial again",
            T::LangName => "English",
            T::ReviveWatch => "Continue: watch an ad",
            T::ReviveLoading => "Loading ad…",
            T::ReviveNone => "No ad available right now",
            T::AdLabel => "Advertisement",
            T::AdTest => "Test ad: a real ad would play here",
            T::AdReward => "Reward in",
            T::AdSkip => "Skip (no reward)",
            T::AdClose => "Close",
            T::ConsentTitle => "Ads and your privacy",
            T::ConsentBody => "Ornament Jar is free because it shows a few ads: an optional one to continue a run, and now and then one between games. Ads can be personalized using your device's advertising ID, or not personalized. You can change this any time in Settings.",
            T::ConsentPersonal => "Personalized ads",
            T::ConsentGeneral => "Non-personalized ads",
            T::Ads => "Ads",
            T::AdsPersonal => "Personalized",
            T::AdsGeneral => "Not personalized",
            T::Tagline => "Drop. Merge. Make the golden star.",
        },
        Lang::Ar => match t {
            T::Title => "جرة الزينة",
            T::Play => "العب",
            T::Continue => "متابعة",
            T::NewGame => "لعبة جديدة",
            T::Settings => "الإعدادات",
            T::Paused => "اللعبة متوقفة",
            T::Resume => "استئناف",
            T::Restart => "إعادة البدء",
            T::Home => "الرئيسية",
            T::Sound => "المؤثرات الصوتية",
            T::Music => "الموسيقى",
            T::Haptics => "الاهتزاز",
            T::Language => "اللغة",
            T::On => "تشغيل",
            T::Off => "إيقاف",
            T::Back => "رجوع",
            T::Score => "النقاط",
            T::Best => "الأفضل",
            T::Next => "التالي",
            T::Overflowed => "امتلأت الجرة",
            T::PlayAgain => "العب مرة أخرى",
            T::NewBest => "رقم قياسي جديد!",
            T::TutorialAim => "اسحب للتصويب ثم اترك للإسقاط",
            T::TutorialMerge => "كل زينتين متماثلتين تندمجان في زينة أكبر",
            T::GoldenStar => "نجمة ذهبية!",
            T::Star => "نجمة!",
            T::ShowTutorial => "إظهار الشرح مرة أخرى",
            T::LangName => "العربية",
            T::ReviveWatch => "تابع بمشاهدة إعلان",
            T::ReviveLoading => "جار تحميل الإعلان…",
            T::ReviveNone => "لا يتوفر إعلان الآن",
            T::AdLabel => "إعلان",
            T::AdTest => "إعلان تجريبي: هنا يظهر الإعلان الحقيقي",
            T::AdReward => "المكافأة بعد",
            T::AdSkip => "تخط بدون مكافأة",
            T::AdClose => "إغلاق",
            T::ConsentTitle => "الإعلانات وخصوصيتك",
            T::ConsentBody => "جرة الزينة مجانية لأنها تعرض بعض الإعلانات: إعلان اختياري لمتابعة الجولة، وإعلان بين الألعاب من حين لآخر. يمكن أن تكون الإعلانات مخصصة باستخدام معرف الإعلانات في جهازك، أو غير مخصصة. يمكنك تغيير ذلك في أي وقت من الإعدادات.",
            T::ConsentPersonal => "إعلانات مخصصة",
            T::ConsentGeneral => "إعلانات غير مخصصة",
            T::Ads => "الإعلانات",
            T::AdsPersonal => "مخصصة",
            T::AdsGeneral => "غير مخصصة",
            T::Tagline => "أسقط، ادمج، واصنع النجمة الذهبية",
        },
    }
}

pub fn is_rtl(lang: Lang) -> bool {
    matches!(lang, Lang::Ar)
}

/// Converts logical text into what a left-to-right glyph renderer must draw.
/// Text without right-to-left characters comes back unchanged.
pub fn shape(text: &str) -> String {
    if !text.chars().any(is_rtl_char) {
        return text.to_owned();
    }
    let joined = ar_reshaper::reshape_line(text);
    let info = BidiInfo::new(&joined, None);
    let mut out = String::with_capacity(joined.len());
    for para in &info.paragraphs {
        // Visual runs, left to right. A right-to-left run is reversed, and
        // its brackets are mirrored: "(" in Arabic text is drawn as ")".
        let (levels, runs) = info.visual_runs(para, para.range.clone());
        for run in runs {
            let text = &joined[run.clone()];
            if levels[run.start].is_rtl() {
                out.extend(text.chars().rev().map(mirror));
            } else {
                out.push_str(text);
            }
        }
    }
    out
}

/// The Unicode bidi mirror of the brackets used in our text.
fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        _ => c,
    }
}

fn is_rtl_char(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF)
}
