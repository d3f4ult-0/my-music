use leptos::prelude::*;

#[component]
pub fn IconSvg(
    #[prop(default = 18)] size: u32,
    #[prop(default = "")] class: &'static str,
    #[prop(default = false)] fill: bool,
    children: Children,
) -> impl IntoView {
    let fill_attr = if fill { "currentColor" } else { "none" };
    view! {
        <svg
            xmlns="http://www.w3.org/2000/svg"
            width=size
            height=size
            viewBox="0 0 24 24"
            fill=fill_attr
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
            class=class
        >
            {children()}
        </svg>
    }
}

#[component]
pub fn PlayIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class fill=true>
            <polygon points="6 3 20 12 6 21 6 3" />
        </IconSvg>
    }
}

#[component]
pub fn PauseIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class fill=true>
            <rect x="6" y="4" width="4" height="16" />
            <rect x="14" y="4" width="4" height="16" />
        </IconSvg>
    }
}

#[component]
pub fn SkipBackIcon(#[prop(default = 20)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class fill=true>
            <polygon points="19 20 9 12 19 4 19 20" />
            <line x1="5" y1="19" x2="5" y2="5" />
        </IconSvg>
    }
}

#[component]
pub fn SkipForwardIcon(#[prop(default = 20)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class fill=true>
            <polygon points="5 4 15 12 5 20 5 4" />
            <line x1="19" y1="5" x2="19" y2="19" />
        </IconSvg>
    }
}

#[component]
pub fn ShuffleIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <polyline points="16 3 21 3 21 8" />
            <line x1="4" y1="20" x2="21" y2="3" />
            <polyline points="21 16 21 21 16 21" />
            <line x1="15" y1="15" x2="21" y2="21" />
            <line x1="4" y1="4" x2="9" y2="9" />
        </IconSvg>
    }
}

#[component]
pub fn RepeatIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <polyline points="17 1 21 5 17 9" />
            <path d="M3 11V9a4 4 0 0 1 4-4h14" />
            <polyline points="7 23 3 19 7 15" />
            <path d="M21 13v2a4 4 0 0 1-4 4H3" />
        </IconSvg>
    }
}

#[component]
pub fn Repeat1Icon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <polyline points="17 1 21 5 17 9" />
            <path d="M3 11V9a4 4 0 0 1 4-4h14" />
            <polyline points="7 23 3 19 7 15" />
            <path d="M21 13v2a4 4 0 0 1-4 4H3" />
            <path d="M11 10h1v4" />
        </IconSvg>
    }
}

#[component]
pub fn HeartIcon(
    #[prop(default = 18)] size: u32,
    #[prop(default = "")] class: &'static str,
    #[prop(default = false)] filled: bool,
) -> impl IntoView {
    view! {
        <IconSvg size=size class=class fill=filled>
            <path d="M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z" />
        </IconSvg>
    }
}

#[component]
pub fn MicIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="m12 8-9.04 9.06a2.82 2.82 0 1 0 3.98 3.98L16 12" />
            <circle cx="17" cy="7" r="5" />
        </IconSvg>
    }
}

#[component]
pub fn SlidersIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <line x1="4" y1="21" x2="4" y2="14" />
            <line x1="4" y1="10" x2="4" y2="3" />
            <line x1="12" y1="21" x2="12" y2="12" />
            <line x1="12" y1="8" x2="12" y2="3" />
            <line x1="20" y1="21" x2="20" y2="16" />
            <line x1="20" y1="12" x2="20" y2="3" />
            <line x1="1" y1="14" x2="7" y2="14" />
            <line x1="9" y1="8" x2="15" y2="8" />
            <line x1="17" y1="16" x2="23" y2="16" />
        </IconSvg>
    }
}

#[component]
pub fn ListMusicIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="M21 15V6" />
            <path d="M18.5 18a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5Z" />
            <path d="M12 12H3" />
            <path d="M16 6H3" />
            <path d="M12 18H3" />
        </IconSvg>
    }
}

#[component]
pub fn Volume2Icon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" />
            <path d="M15.54 8.46a5 5 0 0 1 0 7.07" />
            <path d="M19.07 4.93a10 10 0 0 1 0 14.14" />
        </IconSvg>
    }
}

#[component]
pub fn VolumeXIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" />
            <line x1="22" y1="9" x2="16" y2="15" />
            <line x1="16" y1="9" x2="22" y2="15" />
        </IconSvg>
    }
}

#[component]
pub fn HomeIcon(#[prop(default = 20)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="m3 9 9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
            <polyline points="9 22 9 12 15 12 15 22" />
        </IconSvg>
    }
}

#[component]
pub fn SearchIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <circle cx="11" cy="11" r="8" />
            <path d="m21 21-4.3-4.3" />
        </IconSvg>
    }
}

#[component]
pub fn RadioIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="M4.9 19.1C1 15.2 1 8.8 4.9 4.9" />
            <path d="M7.8 16.2c-2.3-2.3-2.3-6.1 0-8.5" />
            <circle cx="12" cy="12" r="2" />
            <path d="M16.2 7.8c2.3 2.3 2.3 6.1 0 8.5" />
            <path d="M19.1 4.9C23 8.8 23 15.1 19.1 19" />
        </IconSvg>
    }
}

#[component]
pub fn WifiOffIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <line x1="2" y1="2" x2="22" y2="22" />
            <path d="M8.5 16.5a5 5 0 0 1 7 0" />
            <path d="M2 8.82a15 15 0 0 1 4.17-2.65" />
            <path d="M10.66 5c4.01-.36 8.14.9 11.34 3.76" />
            <path d="M16.85 11.25a10 10 0 0 1 2.22 1.68" />
            <path d="M5 12.5a10 10 0 0 1 5.17-2.39" />
            <circle cx="12" cy="20" r="1" />
        </IconSvg>
    }
}

#[component]
pub fn DiscIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <circle cx="12" cy="12" r="10" />
            <circle cx="12" cy="12" r="2" />
        </IconSvg>
    }
}

#[component]
pub fn MusicIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="M9 18V5l12-2v13" />
            <circle cx="6" cy="18" r="3" />
            <circle cx="18" cy="16" r="3" />
        </IconSvg>
    }
}

#[component]
pub fn UploadIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
            <polyline points="17 8 12 3 7 8" />
            <line x1="12" y1="3" x2="12" y2="15" />
        </IconSvg>
    }
}

#[component]
pub fn DownloadIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
            <polyline points="7 10 12 15 17 10" />
            <line x1="12" y1="15" x2="12" y2="3" />
        </IconSvg>
    }
}

#[component]
pub fn PlusIcon(#[prop(default = 16)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="M5 12h14" />
            <path d="M12 5v14" />
        </IconSvg>
    }
}

#[component]
pub fn TrashIcon(#[prop(default = 16)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="M3 6h18" />
            <path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6" />
            <path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2" />
        </IconSvg>
    }
}

#[component]
pub fn XIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="M18 6 6 18" />
            <path d="m6 6 12 12" />
        </IconSvg>
    }
}

#[component]
pub fn CheckIcon(#[prop(default = 16)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <polyline points="20 6 9 17 4 12" />
        </IconSvg>
    }
}

#[component]
pub fn ChevronDownIcon(#[prop(default = 24)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="m6 9 6 6 6-6" />
        </IconSvg>
    }
}

#[component]
pub fn ChevronLeftIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="m15 18-6-6 6-6" />
        </IconSvg>
    }
}

#[component]
pub fn ChevronRightIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="m9 18 6-6-6-6" />
        </IconSvg>
    }
}

#[component]
pub fn MaximizeIcon(#[prop(default = 17)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <polyline points="15 3 21 3 21 9" />
            <polyline points="9 21 3 21 3 15" />
            <line x1="21" y1="3" x2="14" y2="10" />
            <line x1="3" y1="21" x2="10" y2="14" />
        </IconSvg>
    }
}

#[component]
pub fn MinimizeIcon(#[prop(default = 20)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <polyline points="4 14 10 14 10 20" />
            <polyline points="20 10 14 10 14 4" />
            <line x1="14" y1="10" x2="21" y2="3" />
            <line x1="3" y1="21" x2="10" y2="14" />
        </IconSvg>
    }
}

#[component]
pub fn SettingsIcon(#[prop(default = 18)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <circle cx="12" cy="12" r="3" />
            <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z" />
        </IconSvg>
    }
}

#[component]
pub fn ZapIcon(#[prop(default = 16)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class fill=true>
            <polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2" />
        </IconSvg>
    }
}

#[component]
pub fn BookOpenIcon(#[prop(default = 16)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="M2 3h6a4 4 0 0 1 4 4v14a3 3 0 0 0-3-3H2z" />
            <path d="M22 3h-6a4 4 0 0 0-4 4v14a3 3 0 0 1 3-3h7z" />
        </IconSvg>
    }
}

#[component]
pub fn FolderPlusIcon(#[prop(default = 16)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="M12 10v6" />
            <path d="M9 13h6" />
            <path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" />
        </IconSvg>
    }
}

#[component]
pub fn LibraryIcon(#[prop(default = 19)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="m16 6 4 14" />
            <path d="M12 6v14" />
            <path d="M8 8v12" />
            <path d="M4 4v16" />
        </IconSvg>
    }
}

#[component]
pub fn FlagIcon(#[prop(default = 16)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1z" />
            <line x1="4" y1="22" x2="4" y2="15" />
        </IconSvg>
    }
}

#[component]
pub fn ShieldIcon(#[prop(default = 24)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10" />
            <path d="m9 12 2 2 4-4" />
        </IconSvg>
    }
}

#[component]
pub fn HistoryIcon(#[prop(default = 24)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" />
            <path d="M3 3v5h5" />
            <path d="M12 7v5l4 2" />
        </IconSvg>
    }
}

#[component]
pub fn HardDriveIcon(#[prop(default = 16)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <line x1="22" y1="12" x2="2" y2="12" />
            <path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z" />
            <line x1="6" y1="16" x2="6.01" y2="16" />
            <line x1="10" y1="16" x2="10.01" y2="16" />
        </IconSvg>
    }
}

#[component]
pub fn CopyIcon(#[prop(default = 16)] size: u32, #[prop(default = "")] class: &'static str) -> impl IntoView {
    view! {
        <IconSvg size=size class=class>
            <rect x="9" y="9" width="13" height="13" rx="2" ry="2" />
            <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
        </IconSvg>
    }
}
