//! Settings > Dock, under the Notch's switch: "Browse Notch plugins". The list (`notch_core::plugins::catalog`) is asked for only
//! when the owner clicks, in one GET; nothing is downloaded or run: "Get" opens the plugin's page, with the address kept here.

use std::sync::Mutex;

use gpui_kit::assets::IconName as L;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use notch_core::plugins::catalog::{self, Entry};

use crate::settings_view::{button, card};
use crate::t;
use crate::theme::Palette;

#[derive(Default)]
struct State {
    loading: bool,
    got: Option<Result<Vec<Entry>, String>>,
}

static STATE: Mutex<State> = Mutex::new(State { loading: false, got: None });

fn fetch() -> Result<Vec<Entry>, String> {
    use std::io::Read;
    let resp = crate::addons::agent().get(&format!("https://{}{}", catalog::HOST, catalog::PATH)).call().map_err(|e| e.to_string())?;
    if resp.status().as_u16() != 200 {
        return Err(format!("HTTP {}", resp.status().as_u16()));
    }
    let mut body = String::new();
    resp.into_body().into_reader().take(256 * 1024).read_to_string(&mut body).map_err(|e| e.to_string())?;
    catalog::parse(&body).ok_or_else(|| "not a plugin list".into())
}

fn load(cx: &mut App) {
    {
        let mut st = STATE.lock().unwrap();
        if st.loading {
            return;
        }
        st.loading = true;
    }
    cx.refresh_windows();
    cx.spawn(async move |cx| {
        let got = cx.background_spawn(async { fetch() }).await;
        if let Err(e) = &got {
            log::warn!("notch plugin catalog: {e}");
        }
        *STATE.lock().unwrap() = State { loading: false, got: Some(got) };
        cx.update(|cx| cx.refresh_windows());
    })
    .detach();
}

/// "Get": the address comes from the list fetched here, never from the page.
fn open(id: &str) {
    let url = STATE.lock().unwrap().got.as_ref().and_then(|g| g.as_ref().ok()).and_then(|l| l.iter().find(|e| e.id == id)).map(|e| e.url.clone());
    if let Some(url) = url {
        std::thread::spawn(move || {
            let _ = rf_win::shell::open(std::path::Path::new(&url));
        });
    }
}

pub(crate) fn card_with_list(p: &Palette) -> AnyElement {
    let st = STATE.lock().unwrap();
    let label = if st.loading { t!("Yükleniyor…") } else if st.got.is_some() { t!("Yenile") } else { t!("Göz at") };
    let head = card(
        p,
        L::Package,
        t!("Notch eklentilerine göz at"),
        Some(t!("Eklenti listesini yalnız sen tıklayınca, bir kez indirir. Peeka eklenti indirmez ve çalıştırmaz: \"Al\" eklentinin sayfasını açar.")),
        button("notch-catalog", p, label, |_, cx| load(cx)),
    );
    let rows: Vec<AnyElement> = match &st.got {
        None => vec![],
        Some(Err(_)) => vec![div().px_4().text_xs().text_color(p.text_secondary).child(t!("Liste alınamadı; bağlantını denetleyip yeniden dene.")).into_any_element()],
        Some(Ok(list)) if list.is_empty() => vec![div().px_4().text_xs().text_color(p.text_secondary).child(t!("Listede henüz eklenti yok.")).into_any_element()],
        Some(Ok(list)) => list
            .iter()
            .map(|e| {
                let id = e.id.clone();
                h_flex()
                    .px_4()
                    .py_2()
                    .gap_4()
                    .items_center()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().text_sm().child(format!("{} · {}", e.name, e.publisher)))
                            .child(div().text_xs().text_color(p.text_secondary).child(e.description.clone())),
                    )
                    .child(button(SharedString::from(format!("notch-catalog-get-{}", e.id)), p, t!("Al"), move |_, _| open(&id)))
                    .into_any_element()
            })
            .collect(),
    };
    v_flex().gap_2().child(head).children(rows).into_any_element()
}
