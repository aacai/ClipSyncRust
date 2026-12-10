//! The Material icon paths shared by the egui and GPUI frontends.

macro_rules! icons {
    ($($name:ident => $path:ident),+ $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
        pub enum Icon {
            $($name),+
        }

        pub const ALL: &[Icon] = &[$(Icon::$name),+];

        impl Icon {
            pub const fn path(self) -> &'static str {
                match self {
                    $(Self::$name => $path),+
                }
            }

            #[allow(dead_code)]
            pub const fn asset_path(self) -> &'static str {
                match self {
                    $(Self::$name => concat!("icons/clipsync-", stringify!($name), ".svg")),+
                }
            }
        }
    };
}

icons! {
    Search => SEARCH,
    Send => SEND,
    Plus => ADD,
    Select => SELECT_ALL,
    Undo => UNDO,
    Trash => DELETE,
    Copy => CONTENT_COPY,
    Pin => PUSH_PIN,
    More => MORE_VERT,
    Key => VPN_KEY,
    Settings => SETTINGS,
    Logout => LOGOUT,
    Close => CLOSE,
    Check => CHECK_CIRCLE,
    Warning => WARNING,
    Devices => LAPTOP,
    Clipboard => CONTENT_PASTE,
    Refresh => REFRESH,
    Export => FILE_UPLOAD,
    Edit => EDIT,
    Note => EVENT_NOTE,
    Duplicate => FILTER_NONE,
    Info => INFO,
    ArrowUp => ARROW_UPWARD,
    ArrowDown => ARROW_DOWNWARD,
    Top => VERTICAL_ALIGN_TOP,
    Bottom => VERTICAL_ALIGN_BOTTOM,
    Position => FORMAT_LIST_NUMBERED,
    Shield => VERIFIED_USER,
    Translate => TRANSLATE,
    Attach => LINK,
    Download => FILE_DOWNLOAD,
    OpenInNew => OPEN_IN_NEW,
    ArrowBack => ARROW_BACK,
    ChevronRight => CHEVRON_RIGHT,
    Crop => CROP,
    Videocam => VIDEOCAM,
    Stop => STOP,
}

const ARROW_BACK: &str = "M20,11H7.83l5.59,-5.59L12,4l-8,8 8,8 1.41,-1.41L7.83,13H20v-2z";
const SETTINGS: &str = "M19.14,12.94c0.04,-0.3,0.06,-0.61,0.06,-0.94c0,-0.32,-0.02,-0.64,-0.07,-0.94l2.03,-1.58a0.49,0.49,0,0,0,0.12,-0.61l-1.92,-3.32a0.488,0.488,0,0,0,-0.59,-0.22l-2.39,0.96c-0.5,-0.38,-1.03,-0.7,-1.62,-0.94l-0.36,-2.54a0.484,0.484,0,0,0,-0.48,-0.41h-3.84c-0.24,0,-0.43,0.17,-0.47,0.41l-0.36,2.54c-0.59,0.24,-1.13,0.57,-1.62,0.94l-2.39,-0.96c-0.22,-0.08,-0.47,0,-0.59,0.22L2.74,8.87c-0.12,0.21,-0.08,0.47,0.12,0.61l2.03,1.58c-0.05,0.3,-0.09,0.63,-0.09,0.94s0.02,0.64,0.07,0.94l-2.03,1.58a0.49,0.49,0,0,0,-0.12,0.61l1.92,3.32c0.12,0.22,0.37,0.29,0.59,0.22l2.39,-0.96c0.5,0.38,1.03,0.7,1.62,0.94l0.36,2.54c0.05,0.24,0.24,0.41,0.48,0.41h3.84c0.24,0,0.44,-0.17,0.47,-0.41l0.36,-2.54c0.59,-0.24,1.13,-0.56,1.62,-0.94l2.39,0.96c0.22,0.08,0.47,0,0.59,-0.22l1.92,-3.32c0.12,-0.22,0.07,-0.47,-0.12,-0.61l-2.01,-1.58zM12,15.6c-1.98,0,-3.6,-1.62,-3.6,-3.6s1.62,-3.6,3.6,-3.6s3.6,1.62,3.6,3.6s-1.62,3.6,-3.6,3.6z";
const EDIT: &str = "M3,17.25V21h3.75L17.81,9.94l-3.75,-3.75L3,17.25zM20.71,7.04c0.39,-0.39 0.39,-1.02 0,-1.41l-2.34,-2.34c-0.39,-0.39 -1.02,-0.39 -1.41,0l-1.83,1.83 3.75,3.75 1.83,-1.83z";
const CROP: &str = "M17,15h2V7c0,-1.1 -0.9,-2 -2,-2H9v2h8v8zM7,17V1H5v4H1v2h4v12c0,1.1 0.9,2 2,2h12v4h2v-4h4v-2H7z";
const VIDEOCAM: &str = "M17,10.5V7c0,-0.55 -0.45,-1 -1,-1H4c-0.55,0 -1,0.45 -1,1v10c0,0.55 0.45,1 1,1h12c0.55,0 1,-0.45 1,-1v-3.5l4,4v-11l-4,4z";
const STOP: &str = "M6,6h12v12H6z";
const INFO: &str = "M11,7h2v2h-2zM11,11h2v6h-2zM12,2C6.48,2 2,6.48 2,12s4.48,10 10,10 10,-4.48 10,-10S17.52,2 12,2zM10,17v-4h2v4h-2zM14,17h-2v-6h-2v-2h4v8z";
const EVENT_NOTE: &str = "M17,10L7,10v2h10v-2zM19,3h-1L18,1h-2v2L8,3L8,1L6,1v2L5,3c-1.11,0 -1.99,0.9 -1.99,2L3,19c0,1.1 0.89,2 2,2h14c1.1,0 2,-0.9 2,-2L21,5c0,-1.1 -0.9,-2 -2,-2zM19,19L5,19L5,8h14v11zM14,14L7,14v2h7v-2z";
const ARROW_UPWARD: &str = "M4,12l1.41,1.41L11,7.83V20h2V7.83l5.58,5.59L20,12l-8,-8 -8,8z";
const ARROW_DOWNWARD: &str = "M20,12l-1.41,-1.41L13,16.17V4h-2v12.17l-5.58,-5.59L4,12l8,8 8,-8z";
const VERTICAL_ALIGN_TOP: &str = "M8,11h3v10h2V11h3l-4,-4 -4,4zM4,3v2h16V3H4z";
const VERTICAL_ALIGN_BOTTOM: &str = "M8,13h3V3h2v10h3l-4,4 -4,-4zM4,19v2h16v-2H4z";
const FORMAT_LIST_NUMBERED: &str = "M2,17h2v0.5H3v1h1v0.5H2v1h3v-4H2v1zM3,8h1V4H2v1h1v3zM2,11h1.8L2,13.1v0.9h3v-1H3.2L5,10.9V10H2v1zM20,4h-8v2h8V4zM20,12h-8v2h8v-2zM20,20h-8v2h8v-2z";
const SELECT_ALL: &str = "M19,5v14H5V5H19M19,3H5C3.9,3 3,3.9 3,5v14c0,1.1 0.9,2 2,2h14c1.1,0 2,-0.9 2,-2V5c0,-1.1-0.9,-2-2,-2L19,3z";
const FILTER_NONE: &str = "M3,5L1,5v16c0,1.1 0.9,2 2,2h16v-2L3,21L3,5zM21,1L7,1c-1.1,0 -2,0.9 -2,2v14c0,1.1 0.9,2 2,2h14c1.1,0 2,-0.9 2,-2L23,3c0,-1.1 -0.9,-2 -2,-2zM21,17L7,17L7,3h14v14z";
const TRANSLATE: &str = "M12.87,15.07l-2.54,-2.51 0.03,-0.03c1.74,-1.94 2.98,-4.17 3.71,-6.53L17,6L17,4h-7L10,2L8,2v2L1,4v1.99h11.17C11.5,7.92 10.44,9.75 9,11.35 8.07,10.32 7.3,9.19 6.69,8h-2c0.73,1.63 1.73,3.17 2.98,4.56l-5.09,5.02L4,19l5,-5 3.11,3.11 0.76,-2.04zM18.5,10h-2L12,22h2l1.12,-3h4.75L21,22h2l-4.5,-12zM15.64,17l1.62,-4.33L18.87,17h-3.23z";
const MORE_VERT: &str = "M12,8c1.1,0 2,-0.9 2,-2s-0.9,-2 -2,-2 -2,0.9 -2,2 0.9,2 2,2zM12,10c-1.1,0 -2,0.9 -2,2s0.9,2 2,2 2,-0.9 2,-2 -0.9,-2 -2,-2zM12,16c-1.1,0 -2,0.9 -2,2s0.9,2 2,2 2,-0.9 2,-2 -0.9,-2 -2,-2z";
const FILE_UPLOAD: &str = "M9,16h6v-6h4l-7,-7 -7,7h4v6zM5,18h14v2H5v-2z";
const UNDO: &str = "M12.5,8c-2.65,0 -5.05,0.99 -6.9,2.6L2,9v9h9l-3.62,-3.62c1.39,-1.16 3.16,-1.88 5.12,-1.88 3.95,0 7.29,2.63 8.33,6.26L23.09,14.94C21.88,10.96 17.65,8 12.5,8z";
const ADD: &str = "M19,13h-6v6h-2v-6H5v-2h6V5h2v6h6v2z";
const CONTENT_PASTE: &str = "M19,2h-4.18C14.4,0.84 13.3,0 12,0c-1.3,0 -2.4,0.84 -2.82,2H5c-1.1,0 -2,0.9 -2,2v16c0,1.1 0.9,2 2,2h14c1.1,0 2,-0.9 2,-2V4c0,-1.1 -0.9,-2 -2,-2zM12,2c0.55,0 1,0.45 1,1s-0.45,1 -1,1 -1,-0.45 -1,-1 0.45,-1 1,-1zM19,20H5V4h2v3h10V4h2v16z";
const CONTENT_COPY: &str = "M16,1H4C2.9,1 2,1.9 2,3v14h2V3h12V1zM19,5H8C6.9,5 6,5.9 6,7v14c0,1.1 0.9,2 2,2h11c1.1,0 2,-0.9 2,-2V7C21,5.9 20.1,5 19,5zM19,21H8V7h11V21z";
const PUSH_PIN: &str = "M16,9V4h1c0.55,0 1,-0.45 1,-1s-0.45,-1 -1,-1H7C6.45,2 6,2.45 6,3s0.45,1 1,1h1v5c0,1.66 -1.34,3 -3,3v2h5.97v7l1,1 1,-1v-7H19v-2c-1.66,0 -3,-1.34 -3,-3z";
const DELETE: &str =
    "M6,19c0,1.1 0.9,2 2,2h8c1.1,0 2,-0.9 2,-2V7H6V19zM19,4h-3.5l-1,-1h-5l-1,1H5v2h14V4z";
const FILE_DOWNLOAD: &str = "M19,9h-4V3H9v6H5l7,7L19,9zM5,18v2h14v-2H5z";
const OPEN_IN_NEW: &str = "M19,19H5V5h7V3H5C3.89,3 3,3.9 3,5v14c0,1.1 0.89,2 2,2h14c1.1,0 2,-0.9 2,-2v-7h-2V19zM14,3v2h3.59l-9.83,9.83 1.41,1.41L19,6.41V10h2V3H14z";
const SEND: &str = "M2.01,21L23,12 2.01,3 2,10l15,2 -15,2z";
const LINK: &str = "M3.9,12c0,-1.71 1.39,-3.1 3.1,-3.1h4V7H7C4.24,7 2,9.24 2,12s2.24,5 5,5h4v-1.9H7c-1.71,0 -3.1,-1.39 -3.1,-3.1zM8.5,11h7v2h-7V11zM17,7h-4v1.9h4c1.71,0 3.1,1.39 3.1,3.1s-1.39,3.1 -3.1,3.1h-4V17h4c2.76,0 5,-2.24 5,-5s-2.24,-5 -5,-5z";
const SEARCH: &str = "M15.5,14h-0.79l-0.28,-0.27C15.41,12.59 16,11.11 16,9.5 16,5.91 13.09,3 9.5,3S3,5.91 3,9.5 5.91,16 9.5,16c1.61,0 3.09,-0.59 4.23,-1.57l0.27,0.28v0.79l5,4.99L20.49,19l-4.99,-5zM9.5,14C7.01,14 5,11.99 5,9.5S7.01,5 9.5,5 14,7.01 14,9.5 11.99,14 9.5,14z";
const CLOSE: &str = "M19,6.41L17.59,5 12,10.59 6.41,5 5,6.41 10.59,12 5,17.59 6.41,19 12,13.41 17.59,19 19,17.59 13.41,12z";
const VERIFIED_USER: &str = "M12,1L3,5v6c0,5.55 3.84,10.74 9,12 5.16,-1.26 9,-6.45 9,-12V5L12,1zM10.94,15.54L7.5,12.1l1.41,-1.41 2.03,2.03 4.65,-4.65 1.41,1.41 -6.06,6.06z";
const REFRESH: &str = "M17.65,6.35C16.2,4.9 14.21,4 12,4c-4.42,0 -7.99,3.58 -8,8s3.58,8 8,8c3.73,0 6.84,-2.55 7.73,-6h-2.08c-0.82,2.33 -3.04,4 -5.65,4 -3.31,0 -6,-2.69 -6,-6s2.69,-6 6,-6c1.66,0 3.14,0.69 4.22,1.78L13,11h7V4l-2.35,2.35z";
const CHECK_CIRCLE: &str = "M12,2C6.48,2 2,6.48 2,12s4.48,10 10,10 10,-4.48 10,-10S17.52,2 12,2zM10,17l-5,-5 1.41,-1.41L10,14.17l7.59,-7.59L19,8l-9,9z";
const WARNING: &str = "M1,21h22L12,2 1,21zM13,18h-2v-2h2v2zM13,14h-2v-4h2v4z";
const VPN_KEY: &str = "M12.65,10C11.83,7.67 9.61,6 7,6c-3.31,0 -6,2.69 -6,6s2.69,6 6,6c2.61,0 4.83,-1.67 5.65,-4H17v4h4v-4h2v-2H12.65zM7,14c-1.1,0 -2,-0.9 -2,-2s0.9,-2 2,-2 2,0.9 2,2 -0.9,2 -2,2z";
const LAPTOP: &str = "M20,18c1.1,0 1.99,-0.9 1.99,-2L22,5c0,-1.1 -0.9,-2 -2,-2H4c-1.1,0 -2,0.9 -2,2v11c0,1.1 0.9,2 2,2H0v2h24v-2h-4zM4,5h16v11H4V5z";
const LOGOUT: &str = "M17,7l-1.41,1.41L18.17,11H8v2h10.17l-2.58,2.58L17,17l5,-5zM4,5h8V3H4c-1.1,0 -2,0.9 -2,2v14c0,1.1 0.9,2 2,2h8v-2H4V5z";
const CHEVRON_RIGHT: &str = "M8.59,16.34l4.58,-4.59 -4.58,-4.59L10,5.75l6,6 -6,6z";
