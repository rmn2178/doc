use super::*;
use crate::{
    appearance,
    gfx::Ink,
    menubar::paint::{add_rounded_box, add_visual, retained_rounded_box, rgba},
    scene::Theme,
};
use anyhow::Context;
use windows::{UI::Composition::VisualCollection, Win32::System::SystemInformation::GetLocalTime};

fn days(year: u16, month: u16) -> u16 {
    match month {
        2 if year.is_multiple_of(400) || (year.is_multiple_of(4) && !year.is_multiple_of(100)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

use windows::{
    Foundation::TimeSpan, UI::Composition::ShapeVisual, Win32::Foundation::SYSTEMTIME, core::h,
};

#[derive(PartialEq)]
struct Key {
    unit: f32,
    date: [u16; 3],
    look: appearance::Look,
    forecast: Option<(String, String, String, crate::gfx::WeatherGlyph)>,
}

pub(super) struct Group {
    key: Key,
    visual: ContainerVisual,
    hands: [ShapeVisual; 2],
    angles: [f32; 2],
    size: Vector2,
}

fn angles(hour: u16, minute: u16) -> [f32; 2] {
    [
        f32::from(hour % 12) * 30. + f32::from(minute) / 2.,
        f32::from(minute) * 6.,
    ]
}

pub(super) fn update(
    cache: &mut Option<Group>,
    root: &ContainerVisual,
    gfx: &Gfx,
    unit: f32,
    forecast: Option<&crate::weather::Model>,
    opacity: u32,
) -> Result<(i32, i32)> {
    // SAFETY: GetLocalTime returns a value without retaining pointers.
    let now = unsafe { GetLocalTime() };
    let key = Key {
        unit,
        date: [now.wYear, now.wMonth, now.wDay],
        look: appearance::current(),
        forecast: forecast.map(|m| {
            (
                m.title.clone(),
                m.subtitle.clone(),
                m.degrees.clone(),
                m.glyph,
            )
        }),
    };
    let target = angles(now.wHour, now.wMinute);
    if cache.as_ref().is_none_or(|old| old.key != key) {
        let group = draw(gfx, key, forecast, now)?;
        root.Children()?.RemoveAll()?;
        root.Children()?.InsertAtTop(&group.visual)?;
        root.SetSize(group.size)?;
        if cache.is_none() && system::animations_enabled() {
            let first = gfx.compositor.CreateScalarKeyFrameAnimation()?;
            first.SetDuration(TimeSpan {
                Duration: 220 * 10_000,
            })?;
            first.InsertKeyFrame(0., 0.)?;
            first.InsertKeyFrame(1., 1.)?;
            root.StartAnimation(h!("Opacity"), &first)?;
        }
        *cache = Some(group);
    }
    let group = cache.as_mut().context("missing desktop cards")?;
    group
        .visual
        .SetOpacity((opacity as f32 / 100.).clamp(0., 1.))?;
    if target != group.angles {
        let motion = system::animations_enabled();
        for ((hand, from), to) in group.hands.iter().zip(group.angles).zip(target) {
            hand.SetRotationAngleInDegrees(to)?;
            let step = (to - from).rem_euclid(360.);
            if motion && step > 0. && step <= 6. {
                let tick = gfx.compositor.CreateScalarKeyFrameAnimation()?;
                tick.SetDuration(TimeSpan {
                    Duration: 180 * 10_000,
                })?;
                tick.InsertKeyFrame(0., (to - step).to_radians())?;
                tick.InsertKeyFrame(0.76, (to + step * 0.04).to_radians())?;
                tick.InsertKeyFrame(1., to.to_radians())?;
                hand.StartAnimation(h!("RotationAngle"), &tick)?;
            }
        }
        group.angles = target;
    }
    Ok((group.size.X.ceil() as i32, group.size.Y.ceil() as i32))
}

fn draw(
    gfx: &Gfx,
    key: Key,
    forecast: Option<&crate::weather::Model>,
    now: SYSTEMTIME,
) -> Result<Group> {
    let unit = key.unit;
    let px = |x: f32| (x * unit).round();
    let c = &gfx.compositor;
    let group = c.CreateContainerVisual()?;
    let size = Vector2::new(px(344.), px(if forecast.is_some() { 344. } else { 164. }));
    group.SetSize(size)?;
    let look = key.look;
    let theme = Theme::new(look);
    let ink = if look.light { Ink::Dark } else { Ink::Light };
    let card = |x, y| -> Result<VisualCollection> {
        let panel = theme.panel(gfx, Vector2::new(px(164.), px(164.)), px(27.), unit)?;
        panel.SetOffset(Vector3::new(px(x), px(y), 0.))?;
        group.Children()?.InsertAtTop(&panel)?;
        Ok(panel.Children()?)
    };
    let label = |layers: &VisualCollection,
                 text: &str,
                 center: [f32; 2],
                 font: f32,
                 color: Ink,
                 limit: f32|
     -> Result<()> {
        let b = gfx.text_brush_fitted(text, unit, font, true, color, px(limit))?;
        add_visual(
            c,
            layers,
            &b.brush.cast()?,
            (px(center[0]) - b.width / 2.).round(),
            (px(center[1]) - b.height / 2.).round(),
            b.width,
            b.height,
        )?;
        Ok(())
    };
    let clock = card(0., 0.)?;
    let dial = gfx.clock_dial(px(136.) as u32)?;
    add_visual(
        c,
        &clock,
        &dial.cast()?,
        px(14.),
        px(14.),
        px(136.),
        px(136.),
    )?;
    for hour in 1..=12 {
        let angle = hour as f32 * std::f32::consts::TAU / 12.;
        label(
            &clock,
            &hour.to_string(),
            [82. + angle.sin() * 48., 82. - angle.cos() * 48.],
            12.,
            Ink::Dark,
            23.,
        )?;
    }
    let angles = angles(now.wHour, now.wMinute);
    let hand = |length: f32, width: f32, angle: f32| -> Result<ShapeVisual> {
        let width = px(width).max(1.);
        let (visual, _) = retained_rounded_box(
            c,
            &clock,
            px(82.) - width / 2.,
            px(82.) - px(length),
            width,
            px(length + 5.),
            width / 2.,
            rgba(18, 18, 22, 255),
            None,
        )?;
        visual.SetCenterPoint(Vector3::new(width / 2., px(length), 0.))?;
        visual.SetRotationAngleInDegrees(angle)?;
        Ok(visual)
    };
    let hands = [hand(36., 4.5, angles[0])?, hand(57., 3., angles[1])?];
    add_rounded_box(
        c,
        &clock,
        px(79.),
        px(79.),
        px(6.),
        px(6.),
        px(3.),
        rgba(248, 144, 22, 255),
        None,
    )?;
    let calendar = card(180., 0.)?;
    let month = system::clock_lines(w!("MMMM")).date.to_uppercase();
    label(&calendar, &month, [82., 21.], 12., ink, 142.)?;
    let column = |i: u16| 22. + 20. * f32::from(i % 7);
    for (i, day) in ["S", "M", "T", "W", "T", "F", "S"].iter().enumerate() {
        label(&calendar, day, [column(i as u16), 40.], 10., ink, 17.)?;
    }
    let start = (now.wDayOfWeek + 35 - (now.wDay - 1)) % 7;
    for day in 1..=days(now.wYear, now.wMonth) {
        let index = start + day - 1;
        let x = column(index);
        let y = 57. + 17. * f32::from(index / 7);
        let today = day == now.wDay;
        if today {
            add_rounded_box(
                c,
                &calendar,
                px(x - 8.5),
                px(y - 8.5),
                px(17.),
                px(17.),
                px(8.5),
                rgba(245, 55, 62, 255),
                None,
            )?;
        }
        label(
            &calendar,
            &day.to_string(),
            [x, y],
            10.,
            if today { Ink::Light } else { ink },
            18.,
        )?;
    }
    if let Some(model) = forecast {
        let weather = card(0., 180.)?;
        label(&weather, &model.subtitle, [82., 23.], 13., ink, 138.)?;
        label(&weather, &model.degrees, [82., 61.], 36., ink, 138.)?;
        let icon = gfx.weather_icon(model.glyph, unit * 0.85)?;
        add_visual(
            c,
            &weather,
            &icon.cast()?,
            px(65.),
            px(87.),
            px(34.),
            px(34.),
        )?;
        label(&weather, &model.title, [82., 139.], 12., ink, 142.)?;
    }
    Ok(Group {
        key,
        visual: group,
        hands,
        angles,
        size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Requires the Windows compositor; run explicitly on Windows CI"]
    fn glass_widget_retention() -> Result<()> {
        use windows::Win32::System::WinRT::{
            CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
            DispatcherQueueOptions,
        };
        // SAFETY: dispatcher and all graphics objects live on this test thread.
        let _queue = unsafe {
            CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_STA,
            })?
        };
        let gfx = Gfx::new()?;
        let root = gfx.compositor.CreateContainerVisual()?;
        let weather = crate::weather::Model {
            title: "Partly cloudy".into(),
            subtitle: "Tbilisi".into(),
            degrees: "40°".into(),
            glyph: crate::gfx::WeatherGlyph::PartlyCloudy,
        };
        let mut cache = None;
        for scale in [1., 1.25, 1.5, 2.] {
            let start = std::time::Instant::now();
            update(&mut cache, &root, &gfx, scale, Some(&weather), 100)?;
            let initial = start.elapsed();
            let group = cache.as_ref().context("missing group")?.visual.clone();
            assert_eq!(group.Children()?.Count()?, 3);
            let start = std::time::Instant::now();
            for _ in 0..100 {
                update(&mut cache, &root, &gfx, scale, Some(&weather), 95)?;
            }
            eprintln!(
                "scale {scale}, initial {initial:?}, mean unchanged refresh {:?}",
                start.elapsed() / 100
            );
            assert_eq!(
                cache.as_ref().context("missing retained group")?.visual,
                group
            );
            assert_eq!(root.Children()?.Count()?, 1);
        }
        update(&mut cache, &root, &gfx, 1., None, 100)?;
        assert_eq!(
            cache
                .as_ref()
                .context("missing pair")?
                .visual
                .Children()?
                .Count()?,
            2
        );
        Ok(())
    }

    #[test]
    fn clock_wraps_forward_at_midnight() {
        assert_eq!(angles(23, 59), [359.5, 354.]);
        assert_eq!(angles(0, 0), [0., 0.]);
        assert_eq!(angles(12, 30), [15., 180.]);
    }
    #[test]
    fn calendar_month_lengths() {
        assert_eq!(days(2000, 2), 29);
        assert_eq!(days(2100, 2), 28);
        assert_eq!(days(2028, 2), 29);
        assert_eq!(days(2026, 4), 30);
        assert_eq!(days(2026, 12), 31);
    }
}
