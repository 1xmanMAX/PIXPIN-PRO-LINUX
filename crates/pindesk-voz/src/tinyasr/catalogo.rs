//! **Los modelos de TinyASR** (Android `CatalogoTinyAsr.kt`): uno de ~30–40 MB
//! por grupo de idiomas, 75 en total, fijados al commit [`REVISION`] (ya con
//! licencia Apache-2.0: antes del 29-dic-2026 era GPL) y comprobados con su
//! sha256. Los de Hugging Face son los mismos o mas viejos, asi que son el
//! segundo sitio donde mirar: si el sha256 no cuadra, no valen.
//!
//! La tabla sale de la de Android; no se toca a mano.

/// El commit de `dkaraush/tinyasr` de los modelos y de `librerias/voz-tinyasr`.
pub const REVISION: &str = "388ffb2eb7d3ba39d9c6b39272f2d6a47b1dc454";
const REVISION_HF: &str = "0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239";
/// La ficha y la licencia.
pub const ENLACE: &str = "https://github.com/dkaraush/tinyasr";

/// Un fichero: lo que pesa y el sha256 del `.gz` que se baja, y lo que ocupa
/// abierto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fichero {
    pub nombre: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
    pub abierto: u64,
}

impl Fichero {
    /// De donde se baja, por orden.
    pub fn sitios(&self) -> [String; 2] {
        let n = self.nombre;
        [
            format!("https://raw.githubusercontent.com/dkaraush/tinyasr/{REVISION}/models/{n}.gz"),
            format!(
                "https://huggingface.co/TelegramMessenger/TinyASR/resolve/{REVISION_HF}/models/{n}.gz"
            ),
        ]
    }
}

/// Un modelo de voz y los idiomas que sabe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Modelo {
    pub idiomas: &'static [&'static str],
    pub fichero: Fichero,
}

const fn f(nombre: &'static str, bytes: u64, sha256: &'static str, abierto: u64) -> Fichero {
    Fichero {
        nombre,
        bytes,
        sha256,
        abierto,
    }
}

const fn m(idiomas: &'static [&'static str], fichero: Fichero) -> Modelo {
    Modelo { idiomas, fichero }
}

/// Silero VAD: cuando se habla.
pub const VOZ: Fichero = f(
    "silero_vad.onnx",
    1_936_861,
    "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
    2_204_103,
);
/// `tinylid`: que idioma se habla (solo con dos).
pub const OREJA: Fichero = f(
    "tinylid.bin",
    3_878_012,
    "3c5a84e8ef21c8245f07a9fe1f3ea2c0bf1366b2a2db7ecc26668d491ecf8e79",
    4_443_098,
);

/// Por orden de preferencia: el primero que sabe un idioma es el suyo.
pub const MODELOS: &[Modelo] = &[
    m(
        &["en", "es", "it", "pt"],
        f(
            "en-es-it-pt.tzf",
            32_201_841,
            "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20",
            36_923_569,
        ),
    ),
    m(
        &["fr", "de"],
        f(
            "fr-de.tzf",
            32_274_593,
            "bad824503ae2250abab9004e36e863746e540209e01200a2294314e185a6b226",
            37_013_290,
        ),
    ),
    m(
        &["en", "ru", "uk"],
        f(
            "en-ru-uk.tzf",
            33_400_935,
            "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53",
            38_257_705,
        ),
    ),
    m(
        &["fa"],
        f(
            "fa.tzf",
            35_815_700,
            "aaec798b1752cac92070a21f76ade1eb5773d118990345006f92891978a81514",
            40_114_515,
        ),
    ),
    m(
        &["bn"],
        f(
            "bn.tzf",
            35_834_382,
            "acf676cdf33b97072f83224a5af7af105f1a4d86d7e448b6a4afc5d387cba791",
            40_115_488,
        ),
    ),
    m(
        &["am"],
        f(
            "am.tzf",
            36_730_123,
            "51a75b6df8bdc1b1d220015c5a9849499dfe63b8e1c59b7e9d4fa5777f6bb827",
            41_182_851,
        ),
    ),
    m(
        &["ar"],
        f(
            "ar.tzf",
            31_288_207,
            "5fe1ead077de58c3ad899b9ca8f25bf64797872ca8f8a380d41a8ed927e8cbb4",
            47_732_701,
        ),
    ),
    m(
        &["be"],
        f(
            "be.tzf",
            36_771_925,
            "550c75a2e67f7d9a8f9a294a30d174ea3d4e6823035ce7905581f034c406f744",
            41_182_431,
        ),
    ),
    m(
        &["bg", "sr", "hr", "bs", "sl", "mk"],
        f(
            "bg-sr-hr-bs-sl-mk.tzf",
            36_792_926,
            "633afa5ce0d5f8395bf340c40d74135e8c688e9039d7a29b2f3793ceb1fe55a9",
            41_178_617,
        ),
    ),
    m(
        &["el"],
        f(
            "el.tzf",
            35_845_004,
            "d3f8672c1908d2bcc34c92ee33b32ea89deea0c0e94559b923d5b4a7f3cc2361",
            40_113_843,
        ),
    ),
    m(
        &["en", "fa"],
        f(
            "en-fa.tzf",
            30_111_631,
            "026ec5da9f9eede7619f2c18e1fe2766a389dd6368f998572d2edc7cb9e36411",
            34_619_127,
        ),
    ),
    m(
        &["en", "km"],
        f(
            "en-km.tzf",
            30_127_841,
            "3c967ecf85208ef859f8610084df306b844f01a82f072aeda1413f960774d590",
            34_618_350,
        ),
    ),
    m(
        &["gu", "bn", "pa", "si", "or", "as"],
        f(
            "gu-bn-pa-si-or-as.tzf",
            38_290_793,
            "5199fb8981ed019731d7baa1b078043607814b9c10ee76f0ef741a4583d9c83d",
            42_788_832,
        ),
    ),
    m(
        &["he"],
        f(
            "he.tzf",
            37_799_563,
            "dcda824d137c690816796803af6dfccaab82beb3a1d9387e446803b12aa2d365",
            42_249_722,
        ),
    ),
    m(
        &["hi", "mr", "ur"],
        f(
            "hi-mr-ur.tzf",
            31_845_599,
            "5f537351717b1770462a9d5b5c073e02a8f861b7610afcf517f7b7127cff3840",
            42_916_681,
        ),
    ),
    m(
        &["hu", "fi", "et"],
        f(
            "hu-fi-et.tzf",
            37_774_766,
            "1a9748a89206e1dd0d34111d36e9c26e6ce81118da9258287601adcaaebca353",
            42_240_304,
        ),
    ),
    m(
        &["id", "ms"],
        f(
            "id-ms.tzf",
            31_307_751,
            "6182c427226c7ac59e92690fb86cde8414eba8ecb41af1d048bfb19d0e552756",
            37_020_915,
        ),
    ),
    m(
        &["ja"],
        f(
            "ja.tzf",
            38_764_152,
            "a45ae9ceefd835f445129186d305162ee40a2c7603b2c8bd762e4a51cbb303d7",
            43_302_166,
        ),
    ),
    m(
        &["ka", "hy"],
        f(
            "ka-hy.tzf",
            36_813_389,
            "28977ea8f4dae34968e1bc8f717dc8c34773fdbad97e5991c4fa369e22e5d73b",
            41_183_471,
        ),
    ),
    m(
        &["kk", "ky"],
        f(
            "kk-ky.tzf",
            37_766_871,
            "8cebf29c2f128fbbeed46a93681f47303dc80d0418a723671ba56fe2c2da1f06",
            42_249_763,
        ),
    ),
    m(
        &["ko"],
        f(
            "ko.tzf",
            37_771_646,
            "90628502ceb88b0d06f7d47a0d01f2a2c5be7ff5df940050c8a58837396a24f0",
            42_241_406,
        ),
    ),
    m(
        &["ku"],
        f(
            "ku.tzf",
            36_787_172,
            "9036cad19914bbdef6e57e75632c397bfea8a38fa2c247ac07098deb73e4b04a",
            41_178_347,
        ),
    ),
    m(
        &["lt", "lv"],
        f(
            "lt-lv.tzf",
            36_807_639,
            "908d833e27a77289c20ff114b9567e45836d33eb7b79af037df649906b7d6991",
            41_175_992,
        ),
    ),
    m(
        &["mn"],
        f(
            "mn.tzf",
            36_715_471,
            "4ad0c074a4996f2e7de27a96504b5967fb53dc218b1c701c7c7b34d87f50f295",
            41_184_009,
        ),
    ),
    m(
        &["my"],
        f(
            "my.tzf",
            35_838_550,
            "d0deec7b8c745e5f66424c3b98e745d300b0c5f881372a040216dfcbdffda7ce",
            40_117_529,
        ),
    ),
    m(
        &["nl", "sv", "no", "da", "is", "af"],
        f(
            "nl-sv-no-da-is-af.tzf",
            38_278_216,
            "f3953e13b986071c11fc333ae6d9ca973fc0a67e9364fb5203e4ac7082e8d234",
            42_774_575,
        ),
    ),
    m(
        &["pl", "cs", "sk"],
        f(
            "pl-cs-sk.tzf",
            31_813_790,
            "571550b959e5214de3d8426db75cf108eda63bb532795200c32f0838fbb91849",
            39_697_123,
        ),
    ),
    m(
        &["ro", "sq"],
        f(
            "ro-sq.tzf",
            36_809_390,
            "3ded1e7a2330cf38ebabbf1521d90f91ab6f3c32fbf01be009910fc190546d91",
            41_175_750,
        ),
    ),
    m(
        &["ta", "te", "kn", "ml"],
        f(
            "ta-te-kn-ml.tzf",
            38_749_394,
            "650a602c38c3472f0edc7aed79419fa059dc1b8887dc2e49e2333503add04853",
            43_324_246,
        ),
    ),
    m(
        &["tg"],
        f(
            "tg.tzf",
            36_742_404,
            "33eaf337b15c98673606e8865be06aa5847c329aed16fd623ac80cdf46592785",
            41_182_427,
        ),
    ),
    m(
        &["th", "lo"],
        f(
            "th-lo.tzf",
            36_804_890,
            "eb8454822468b5d6b84846cd51ad92b1714278d435cefb818f8b43de68916e5c",
            41_183_271,
        ),
    ),
    m(
        &["tk"],
        f(
            "tk.tzf",
            36_778_359,
            "17c8a03f92f6a80f3d20536fea81b685b8fe801f7b2226c767cf0f27fb27c967",
            41_178_490,
        ),
    ),
    m(
        &["tr", "az"],
        f(
            "tr-az.tzf",
            31_313_514,
            "84120b4649fa4d0d44888ef149d03cac9e4cdfd895d3dd17739f07cc63c85f67",
            37_020_527,
        ),
    ),
    m(
        &["tt", "ba"],
        f(
            "tt-ba.tzf",
            37_754_690,
            "ef115fb5378a2dfed47504c39383fb64a57561fdc417044e1732a2959b7feb7c",
            42_248_672,
        ),
    ),
    m(
        &["en", "uz"],
        f(
            "uz.tzf",
            34_192_850,
            "525696fb30a35ca5adb5615faec55553f451b9c2aa5401b33fa15bec2ae833b6",
            39_151_265,
        ),
    ),
    m(
        &["vi"],
        f(
            "vi.tzf",
            36_794_081,
            "3181dd5e2382c447fb09e204b90dd43f5cf93d44dab32ee20bb2b162cee139bb",
            41_179_177,
        ),
    ),
    m(
        &["yue"],
        f(
            "yue.tzf",
            39_728_127,
            "8e7cce5aed5c546930259bb7f0eb5073b72194c2a403775b5b30e00c32fec29e",
            44_359_429,
        ),
    ),
    m(
        &["zh"],
        f(
            "zh.tzf",
            37_248_441,
            "5c381dab6ed388ac485c957835e3fe0d67edaebf00c98163b0666dabab478eea",
            49_852_403,
        ),
    ),
];
