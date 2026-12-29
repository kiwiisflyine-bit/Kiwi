use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum YouTubeService {
    Music,
    YouTube,
}

impl YouTubeService {
    pub fn base_url(&self) -> &'static str {
        match self {
            YouTubeService::Music => "https://music.youtube.com/youtubei/v1",
            YouTubeService::YouTube => "https://www.youtube.com/youtubei/v1",
        }
    }

    pub fn origin(&self) -> &'static str {
        match self {
            YouTubeService::Music => "https://music.youtube.com",
            YouTubeService::YouTube => "https://www.youtube.com",
        }
    }
}

/// Client identity profile matching Nugget's `YouTubeClient.swift`.
#[derive(Debug, Clone)]
pub struct YouTubeClient {
    pub client_name: &'static str,
    pub client_version: &'static str,
    pub client_id: u32,
    pub user_agent: &'static str,
    pub login_supported: bool,
    pub use_music_player_endpoint: bool,
    pub is_embedded: bool,
    pub include_user_agent_in_context: bool,
    pub use_signature_timestamp: bool,
    pub use_web_po_tokens: bool,
    pub skip_player_response_validation: bool,
    pub os_name: Option<&'static str>,
    pub os_version: Option<&'static str>,
    pub device_make: Option<&'static str>,
    pub device_model: Option<&'static str>,
    pub android_sdk_version: Option<&'static str>,
    pub platform: Option<&'static str>,
    pub embed_url: Option<&'static str>,
}

pub const WEB_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0";

const TV_USER_AGENT: &str =
    "Mozilla/5.0 (ChromiumStylePlatform) Cobalt/25.lts.30.1034943-gold (unlike Gecko), Unknown_TV_Unknown_0/Unknown (Unknown, Unknown)";

impl YouTubeClient {
    pub fn web_remix() -> Self {
        Self {
            client_name: "WEB_REMIX",
            client_version: "1.20260707.12.00",
            client_id: 67,
            user_agent: WEB_USER_AGENT,
            login_supported: true,
            use_music_player_endpoint: false,
            is_embedded: false,
            include_user_agent_in_context: false,
            use_signature_timestamp: true,
            use_web_po_tokens: true,
            skip_player_response_validation: false,
            os_name: None,
            os_version: None,
            device_make: None,
            device_model: None,
            android_sdk_version: None,
            platform: None,
            embed_url: None,
        }
    }

    pub fn web_music() -> Self {
        Self {
            client_name: "WEB_REMIX",
            client_version: "1.20260707.12.00",
            client_id: 67,
            user_agent: WEB_USER_AGENT,
            login_supported: true,
            use_music_player_endpoint: false,
            is_embedded: false,
            include_user_agent_in_context: true,
            use_signature_timestamp: true,
            use_web_po_tokens: true,
            skip_player_response_validation: false,
            os_name: Some("Windows"),
            os_version: Some("10.0"),
            device_make: None,
            device_model: None,
            android_sdk_version: None,
            platform: Some("DESKTOP"),
            embed_url: None,
        }
    }

    pub fn web() -> Self {
        Self {
            client_name: "WEB",
            client_version: "2.20261002.01.00",
            client_id: 1,
            user_agent: WEB_USER_AGENT,
            login_supported: true,
            use_music_player_endpoint: false,
            is_embedded: false,
            include_user_agent_in_context: true,
            use_signature_timestamp: true,
            use_web_po_tokens: true,
            skip_player_response_validation: false,
            os_name: Some("Windows"),
            os_version: Some("10.0"),
            device_make: None,
            device_model: None,
            android_sdk_version: None,
            platform: Some("DESKTOP"),
            embed_url: None,
        }
    }

    pub fn vision_os() -> Self {
        Self {
            client_name: "VISIONOS",
            client_version: "0.1",
            client_id: 101,
            user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_6) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Safari/605.1.15",
            login_supported: false,
            use_music_player_endpoint: true,
            is_embedded: false,
            include_user_agent_in_context: false,
            use_signature_timestamp: false,
            use_web_po_tokens: false,
            skip_player_response_validation: true,
            os_name: Some("VISION_OS"),
            os_version: Some("1.3"),
            device_make: Some("Apple"),
            device_model: Some("RealityDevice14,1"),
            android_sdk_version: None,
            platform: Some("MOBILE"),
            embed_url: None,
        }
    }

    pub fn android_vr_1_65_10() -> Self {
        Self {
            client_name: "ANDROID_VR",
            client_version: "1.65.10",
            client_id: 28,
            user_agent: "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
            login_supported: false,
            use_music_player_endpoint: true,
            is_embedded: false,
            include_user_agent_in_context: true,
            use_signature_timestamp: false,
            use_web_po_tokens: false,
            skip_player_response_validation: false,
            os_name: Some("Android"),
            os_version: Some("12L"),
            device_make: Some("Oculus"),
            device_model: Some("Quest 3"),
            android_sdk_version: Some("32"),
            platform: None,
            embed_url: None,
        }
    }

    pub fn android_vr_1_61_48() -> Self {
        Self {
            client_name: "ANDROID_VR",
            client_version: "1.61.48",
            client_id: 28,
            user_agent: "com.google.android.apps.youtube.vr.oculus/1.61.48 (Linux; U; Android 12; en_US; Quest 3; Build/SQ3A.220605.009.A1; Cronet/132.0.6808.3)",
            login_supported: false,
            use_music_player_endpoint: true,
            is_embedded: false,
            include_user_agent_in_context: true,
            use_signature_timestamp: false,
            use_web_po_tokens: false,
            skip_player_response_validation: false,
            os_name: Some("Android"),
            os_version: Some("12"),
            device_make: Some("Oculus"),
            device_model: Some("Quest 3"),
            android_sdk_version: Some("32"),
            platform: None,
            embed_url: None,
        }
    }

    pub fn android_vr_1_43_32() -> Self {
        Self {
            client_name: "ANDROID_VR",
            client_version: "1.43.32",
            client_id: 28,
            user_agent: "com.google.android.apps.youtube.vr.oculus/1.43.32 (Linux; U; Android 12; en_US; Quest 3; Build/SQ3A.220605.009.A1; Cronet/107.0.5284.2)",
            login_supported: false,
            use_music_player_endpoint: true,
            is_embedded: false,
            include_user_agent_in_context: true,
            use_signature_timestamp: false,
            use_web_po_tokens: false,
            skip_player_response_validation: false,
            os_name: Some("Android"),
            os_version: Some("12"),
            device_make: Some("Oculus"),
            device_model: Some("Quest 3"),
            android_sdk_version: Some("32"),
            platform: None,
            embed_url: None,
        }
    }

    pub fn ios() -> Self {
        Self {
            client_name: "IOS",
            client_version: "21.26.4",
            client_id: 5,
            user_agent: "com.google.ios.youtube/21.26.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
            login_supported: false,
            use_music_player_endpoint: false,
            is_embedded: false,
            include_user_agent_in_context: true,
            use_signature_timestamp: false,
            use_web_po_tokens: false,
            skip_player_response_validation: false,
            os_name: Some("iPhone"),
            os_version: Some("18.3.2.22D82"),
            device_make: Some("Apple"),
            device_model: Some("iPhone16,2"),
            android_sdk_version: None,
            platform: None,
            embed_url: None,
        }
    }

    pub fn tv_html5_simply_embedded() -> Self {
        Self {
            client_name: "TVHTML5_SIMPLY_EMBEDDED_PLAYER",
            client_version: "2.0",
            client_id: 85,
            user_agent: TV_USER_AGENT,
            login_supported: false,
            use_music_player_endpoint: false,
            is_embedded: true,
            include_user_agent_in_context: false,
            use_signature_timestamp: true,
            use_web_po_tokens: true,
            skip_player_response_validation: false,
            os_name: None,
            os_version: None,
            device_make: None,
            device_model: None,
            android_sdk_version: None,
            platform: None,
            embed_url: Some("https://www.reddit.com/"),
        }
    }

    pub fn tv_html5() -> Self {
        Self {
            client_name: "TVHTML5",
            client_version: "7.20260707.07.00",
            client_id: 7,
            user_agent: TV_USER_AGENT,
            login_supported: true,
            use_music_player_endpoint: false,
            is_embedded: false,
            include_user_agent_in_context: true,
            use_signature_timestamp: true,
            use_web_po_tokens: true,
            skip_player_response_validation: false,
            os_name: None,
            os_version: None,
            device_make: None,
            device_model: None,
            android_sdk_version: None,
            platform: None,
            embed_url: None,
        }
    }

    pub fn mobile_android() -> Self {
        Self {
            client_name: "ANDROID",
            client_version: "21.26.364",
            client_id: 3,
            user_agent: "com.google.android.youtube/21.26.364 (Linux; U; Android 11) gzip",
            login_supported: false,
            use_music_player_endpoint: false,
            is_embedded: false,
            include_user_agent_in_context: true,
            use_signature_timestamp: false,
            use_web_po_tokens: false,
            skip_player_response_validation: false,
            os_name: Some("Android"),
            os_version: Some("11"),
            device_make: None,
            device_model: None,
            android_sdk_version: Some("30"),
            platform: None,
            embed_url: None,
        }
    }
}
