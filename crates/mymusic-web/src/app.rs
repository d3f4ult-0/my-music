use leptos::prelude::*;

use crate::components::layout::AppLayout;
use crate::pages::admin::AdminPage;
use crate::pages::album::AlbumPage;
use crate::pages::artist::ArtistPage;
use crate::pages::favorites::FavoritesPage;
use crate::pages::history::HistoryPage;
use crate::pages::home::HomePage;
use crate::pages::offline::OfflinePage;
use crate::pages::peers::PeersPage;
use crate::pages::playlist_detail::PlaylistPage;
use crate::pages::playlists::PlaylistsOverviewPage;
use crate::pages::search::SearchPage;
use crate::pages::studio::StudioPage;
use crate::state::provide_app_state;

fn strip_query(route: &str) -> &str {
    route.split('?').next().unwrap_or(route)
}

#[component]
pub fn App() -> impl IntoView {
    let state = provide_app_state();

    view! {
        <AppLayout>
            {move || {
                let raw = state.route.get();
                let path = strip_query(&raw);

                if path == "/" || path.is_empty() {
                    view! { <HomePage /> }.into_any()
                } else if path == "/search" {
                    view! { <SearchPage /> }.into_any()
                } else if path == "/offline" {
                    view! { <OfflinePage /> }.into_any()
                } else if path == "/peers" {
                    view! { <PeersPage /> }.into_any()
                } else if path == "/playlists" {
                    view! { <PlaylistsOverviewPage /> }.into_any()
                } else if path == "/favorites" {
                    view! { <FavoritesPage /> }.into_any()
                } else if path == "/history" {
                    view! { <HistoryPage /> }.into_any()
                } else if path == "/studio" {
                    view! { <StudioPage /> }.into_any()
                } else if path == "/admin" {
                    view! { <AdminPage /> }.into_any()
                } else if let Some(id_str) = path.strip_prefix("/albums/") {
                    match id_str.trim().parse::<i64>() {
                        Ok(id) => view! { <AlbumPage id=id /> }.into_any(),
                        Err(_) => view! { <HomePage /> }.into_any(),
                    }
                } else if let Some(id_str) = path.strip_prefix("/artists/") {
                    match id_str.trim().parse::<i64>() {
                        Ok(id) => view! { <ArtistPage id=id /> }.into_any(),
                        Err(_) => view! { <HomePage /> }.into_any(),
                    }
                } else if let Some(id_str) = path.strip_prefix("/playlists/") {
                    match id_str.trim().parse::<i64>() {
                        Ok(id) => view! { <PlaylistPage id=id /> }.into_any(),
                        Err(_) => view! { <PlaylistsOverviewPage /> }.into_any(),
                    }
                } else {
                    view! { <HomePage /> }.into_any()
                }
            }}
        </AppLayout>
    }
}
