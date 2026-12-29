//! Control Center tiles share the bar's hit testing and audio session.
use super::{
    IslandAction, Look, MediaControl, MenuBar, Span, glyph,
    island::{IslandGeometry, popup_surface, track_title},
    paint::{add_rounded_box, add_visual, rgba},
};
use crate::gfx::{Gfx, TransportGlyph};
use anyhow::Result;
use orange_shell::status::Network;
use windows::{UI::Composition::VisualCollection, core::Interface};

pub(super) const HEIGHT: f32 = 278.0;
pub(super) const WIDTH: f32 = 292.0;

impl MenuBar {
    pub(super) fn draw_center(
        &mut self,
        gfx: &Gfx,
        layers: &VisualCollection,
        look: &Look,
        span: Span,
        top: f32,
    ) -> Result<()> {
        let base = IslandGeometry::new(span, top, look);
        let px = |n| base.px(n);
        let ink = base.ink();
        let card = |x, y, w, h| -> Result<_> {
            let g = IslandGeometry {
                left: base.left + px(x),
                top: top + px(y),
                width: px(w),
                ..base
            };
            let content = popup_surface(gfx, look.popup_theme(), layers, g, px(h), px(26.0))?;
            Ok((g, content))
        };
        let text_at = |left: f32,
                       layers: &VisualCollection,
                       text: &str,
                       width: f32,
                       center: f32,
                       bold: bool|
         -> Result<()> {
            let b = gfx.text_brush_fitted(
                text,
                base.scale,
                if bold { 13.0 } else { 11.0 },
                bold,
                ink,
                px(width - left - 10.),
            )?;
            add_visual(
                &gfx.compositor,
                layers,
                &b.brush.cast()?,
                px(left),
                (px(center) - b.height / 2.0).round(),
                b.width,
                b.height,
            )?
            .SetOpacity(if bold { 1.0 } else { 0.78 })?;
            Ok(())
        };
        let label = |layers: &VisualCollection, text: &str, width, center, bold| {
            text_at(16., layers, text, width, center, bold)
        };
        let network = match look.status.network {
            Network::Wifi {
                has_internet: true, ..
            } => "Wi-Fi",
            Network::Wifi { .. } => "No internet",
            Network::Ethernet => "Ethernet",
            Network::Offline => "Offline",
            Network::Airplane => "Airplane mode",
        };
        let net_icon = match look.status.network {
            Network::Wifi { .. } => '\u{E701}',
            Network::Ethernet => glyph::ETHERNET,
            Network::Offline => glyph::OFFLINE,
            Network::Airplane => glyph::AIRPLANE,
        };
        for (x, y, name, description, icon, target) in [
            (
                0.,
                0.,
                network,
                "Network",
                net_icon,
                "ms-settings:network-status",
            ),
            (
                0.,
                72.,
                "Bluetooth",
                "Devices",
                glyph::BLUETOOTH,
                "ms-settings:bluetooth",
            ),
            (
                0.,
                144.,
                "Display",
                "Brightness",
                '\u{E706}',
                "ms-settings:display",
            ),
            (
                151.,
                144.,
                "Focus",
                "Notifications",
                '\u{E708}',
                "ms-settings:notifications",
            ),
        ] {
            let (g, content) = card(x, y, 141., 62.)?;
            let active = matches!(icon, glyph::ETHERNET | '\u{E701}')
                && !matches!(
                    look.status.network,
                    Network::Wifi {
                        has_internet: false,
                        ..
                    }
                );
            let color = if active {
                rgba(26, 128, 248, 248)
            } else {
                g.control_fill()
            };
            add_rounded_box(
                &gfx.compositor,
                &content,
                px(10.),
                px(14.),
                px(34.),
                px(34.),
                px(17.),
                color,
                Some(g.border()),
            )?;
            let mark = gfx.glyph_brush(
                &[(icon, 1.)],
                base.scale,
                if active { crate::gfx::Ink::Light } else { ink },
            )?;
            add_visual(
                &gfx.compositor,
                &content,
                &mark.brush.cast()?,
                (px(27.) - mark.width / 2.).round(),
                (px(31.) - mark.height / 2.).round(),
                mark.width,
                mark.height,
            )?;
            text_at(51., &content, name, 141., 22., true)?;
            text_at(51., &content, description, 141., 40., false)?;
            self.island_hits
                .push(g.hit(0., 0., g.width, px(62.), IslandAction::Settings(target)));
        }
        let (g, content) = card(151., 0., 141., 134.)?;
        if let Some(track) = &look.track {
            if let Some((_, cover)) = &self.cover {
                add_visual(
                    &gfx.compositor,
                    &content,
                    &cover.cast()?,
                    px(16.),
                    px(9.),
                    px(32.),
                    px(32.),
                )?;
            }
            label(&content, track_title(track), 141., 53., true)?;
            if !track.artist.trim().is_empty() {
                label(&content, &track.artist, 141., 69., false)?;
            }
            let toggle = if track.playing {
                TransportGlyph::Pause
            } else {
                TransportGlyph::Play
            };
            for (x, icon, command, enabled) in [
                (
                    30.,
                    TransportGlyph::Previous,
                    MediaControl::Previous,
                    track.previous,
                ),
                (70., toggle, MediaControl::PlayPause, track.toggle),
                (110., TransportGlyph::Next, MediaControl::Next, track.next),
            ] {
                let b = gfx.transport_brush(icon, base.scale, ink)?;
                add_visual(
                    &gfx.compositor,
                    &content,
                    &b.brush.cast()?,
                    (px(x) - b.width / 2.).round(),
                    (px(98.) - b.height / 2.).round(),
                    b.width,
                    b.height,
                )?
                .SetOpacity(if enabled { 1. } else { 0.3 })?;
                if enabled {
                    self.island_hits.push(g.hit(
                        px(x - 19.),
                        px(78.),
                        px(38.),
                        px(40.),
                        IslandAction::Media(command),
                    ));
                }
            }
        } else {
            label(&content, "Not playing", 141., 53., true)?;
            label(&content, "Sound settings", 141., 75., false)?;
            self.island_hits.push(g.hit(
                0.,
                0.,
                g.width,
                px(134.),
                IslandAction::Settings("ms-settings:sound"),
            ));
        }
        let (g, content) = card(0., 216., WIDTH, 62.)?;
        label(&content, "Sound", WIDTH, 18., true)?;
        let more = gfx.text_brush("Quick Settings", base.scale * 0.86, false, ink)?;
        add_visual(
            &gfx.compositor,
            &content,
            &more.brush.cast()?,
            g.width - px(16.) - more.width,
            px(18.) - more.height / 2.,
            more.width,
            more.height,
        )?;
        self.island_hits
            .push(g.hit(px(140.), 0., px(152.), px(29.), IslandAction::QuickFlyout));
        self.island_hits.push(g.hit(
            0.,
            0.,
            px(140.),
            px(29.),
            IslandAction::Settings("ms-settings:sound"),
        ));
        if look.status.volume.is_some() {
            self.draw_sound_row(gfx, &content, g)?;
        } else {
            label(&content, "No audio output", WIDTH, 43., false)?;
        }
        Ok(())
    }
}
