//! S20 update sheet over the main window (Update.swift `UpdateSheet`): what the check found, the
//! release notes, Install with its stages and Cancel, the result note.
use crate::pages::note_line;
use crate::ui::{Act, Cx, Wt, color, font, frame, ns, put, runs};
use objc2_app_kit::{NSAccessibility, NSScrollView, NSView};
use objc2_foundation::{NSDate, NSDateFormatter, NSDateFormatterStyle, NSLocale};
use sidekick_app::board::{Note, Tone};
use sidekick_app::strings::{lang, t, tf};
use sidekick_app::view::{UBtn, update_buttons, update_error, update_hint, update_latest};

/// Pending key of `update --check` (Check now, Check for Updates…).
pub const CHECK: &str = "update";
pub const WIDTH: f64 = 520.0;

fn published(ts: i64) -> String {
    let f = NSDateFormatter::new();
    f.setLocale(Some(&NSLocale::localeWithLocaleIdentifier(&ns(lang()))));
    f.setDateStyle(NSDateFormatterStyle::MediumStyle);
    f.setTimeStyle(NSDateFormatterStyle::NoStyle);
    f.stringFromDate(&NSDate::dateWithTimeIntervalSince1970(ts as f64))
        .to_string()
}

/// Draws the sheet into `doc` (520 wide); returns its height.
pub fn sheet(cx: &mut Cx, doc: &NSView) -> f64 {
    let (th, st) = (cx.th, cx.st);
    let worker = st.role.as_deref() == Some("worker");
    let (x, w) = (20.0, WIDTH - 40.0);
    let bg = cx.boxed(th.surface, 0.0);
    doc.addSubview(&bg);
    let mut y = 20.0;
    put(
        doc,
        &cx.label(&t("Sidekick updates"), &font(17.0, Wt::Semibold), th.text),
        x,
        y,
        w,
        22.0,
    );
    y += 22.0 + 12.0;
    if let Some(n) = &st.update_note {
        y += note_line(cx, doc, x, y, w, n) + 12.0;
    }
    let checking = cx.busy(CHECK) || st.update_checking;
    let busy_line = |cx: &Cx, y: &mut f64, s: &str, c: u32| {
        cx.spinner(doc, x, *y);
        let (l, h) = cx.wrap(s, &font(13.0, Wt::Regular), c, w - 24.0);
        put(doc, &l, x + 24.0, *y, w - 24.0, h);
        *y += h.max(17.0) + 12.0;
    };
    if checking {
        busy_line(cx, &mut y, &t("Checking…"), th.text2);
    }
    match &st.update {
        Some(u) => {
            if let Some(e) = update_error(u) {
                let n = Note {
                    text: e,
                    tone: Tone::Fail,
                };
                y += note_line(cx, doc, x, y, w, &n) + 12.0;
            }
            if u.newer() {
                let f = font(15.0, Wt::Medium);
                let date = u
                    .published_at
                    .map(|p| format!(" · {}", published(p)))
                    .unwrap_or_default();
                let s = runs(&[
                    (
                        &tf(
                            "Sidekick %@ is available",
                            &[&u.latest.as_deref().unwrap_or("")],
                        ),
                        &f,
                        &color(th.text),
                    ),
                    (&date, &f, &color(th.text2)),
                ]);
                let l = cx.label("", &f, th.text);
                l.setAttributedStringValue(&s);
                put(doc, &l, x, y, w, 20.0);
                y += 20.0 + 12.0;
                let i = tf("Installed: %@", &[&u.current.as_deref().unwrap_or("?")]);
                put(
                    doc,
                    &cx.label(&i, &font(13.0, Wt::Regular), th.text2),
                    x,
                    y,
                    w,
                    17.0,
                );
                y += 17.0 + 12.0;
                if let Some(n) = u.notes.as_deref().filter(|n| !n.is_empty()) {
                    // AC72: plain text from outside, never rendered; links in it are not clickable
                    let (l, h) = cx.wrap(n, &font(12.0, Wt::Regular), th.text, w - 20.0);
                    l.setSelectable(true);
                    let bh = (h + 20.0).min(160.0);
                    put(doc, &cx.boxed(th.raised, 8.0), x, y, w, bh);
                    let sc = NSScrollView::new(cx.mtm);
                    sc.setHasVerticalScroller(true);
                    sc.setAutohidesScrollers(true);
                    sc.setDrawsBackground(false);
                    let inner = crate::canvas::Flip::new(cx.mtm);
                    frame(&inner, 0.0, 0.0, w - 20.0, h);
                    put(&inner, &l, 0.0, 0.0, w - 20.0, h);
                    sc.setDocumentView(Some(&inner));
                    sc.setAccessibilityLabel(Some(&ns(&t("Release notes"))));
                    put(doc, &sc, x + 10.0, y + 10.0, w - 20.0, bh - 20.0);
                    y += bh + 12.0;
                }
                if let Some((s, tone)) = update_hint(u, worker) {
                    let c = match tone {
                        Some(Tone::Ok) => th.text,
                        Some(_) => th.warn,
                        None => th.text2,
                    };
                    let (l, h) = cx.wrap(&s, &font(13.0, Wt::Regular), c, w);
                    put(doc, &l, x, y, w, h);
                    y += h + 12.0;
                }
            } else if let Some(s) = update_latest(u) {
                cx.symbol(doc, "checkmark.circle", 13.0, th.text, x, y);
                let (l, h) = cx.wrap(&s, &font(13.0, Wt::Regular), th.text, w - 22.0);
                put(doc, &l, x + 22.0, y, w - 22.0, h);
                y += h.max(17.0) + 12.0;
            }
        }
        None if !checking => {
            put(
                doc,
                &cx.label(&t("Not checked yet."), &font(13.0, Wt::Regular), th.text2),
                x,
                y,
                w,
                17.0,
            );
            y += 17.0 + 12.0;
        }
        None => {}
    }
    if !st.update_auto {
        put(
            doc,
            &cx.label(
                &t("Automatic checks are off in Settings."),
                &font(12.0, Wt::Regular),
                th.text2,
            ),
            x,
            y,
            w,
            16.0,
        );
        y += 16.0 + 12.0;
    }
    if let Some(s) = &st.update_stage {
        busy_line(cx, &mut y, s, th.text);
    }
    // All releases left; the buttons right, the last one is the main action
    let all = t("All releases");
    let (b, bw) = {
        let b = cx.button(
            &all,
            Act::OpenUrl(sidekick_app::view::RELEASES.into()),
            false,
        );
        b.setBordered(false);
        b.setAttributedTitle(&crate::ui::attributed(
            &all,
            &font(13.0, Wt::Regular),
            &color(th.accent),
        ));
        let bw = cx.button_w(&b);
        (b, bw)
    };
    put(doc, &b, x - 4.0, y + 2.0, bw, 22.0);
    let mut rx = x + w;
    let esc = |b: &objc2_app_kit::NSButton| b.setKeyEquivalent(&ns("\u{1b}"));
    for ub in update_buttons(st.update.as_ref(), worker, st.update_stage.is_some())
        .into_iter()
        .rev()
    {
        let (title, act, prominent) = match &ub {
            UBtn::Cancel => (t("Cancel"), Act::CancelInstall, false),
            UBtn::CheckNow => (t("Check now"), Act::UpdateCheck, false),
            UBtn::Later => (t("Later"), Act::UpdateClose(true), false),
            UBtn::Close => (t("Close"), Act::UpdateClose(false), false),
            UBtn::Install => (t("Install…"), Act::Install, true),
            UBtn::Download(url) => (t("Download"), Act::OpenUrl(url.clone()), true),
        };
        let b = cx.button(&title, act, prominent);
        match ub {
            UBtn::Cancel | UBtn::Later | UBtn::Close => esc(&b),
            UBtn::CheckNow => b.setEnabled(!checking),
            // the action's name for VoiceOver; the ellipsis stays visible
            UBtn::Install => b.setAccessibilityLabel(Some(&ns(&t("Install")))),
            UBtn::Download(_) => {}
        }
        let bw = cx.button_w(&b);
        rx -= bw;
        put(doc, &b, rx, y, bw, 26.0);
        rx -= 8.0;
    }
    y += 26.0 + 20.0;
    frame(&bg, 0.0, 0.0, WIDTH, y);
    y
}
