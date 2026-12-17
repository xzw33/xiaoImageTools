use image::{imageops, Rgba, RgbaImage};

use crate::contract::{Anchor, Offset, Tiling};

/// 锚点基准位置（未加 offset、未缩放）。offset 正数向内，负数向外。
pub fn anchor_origin(output_w: u32, output_h: u32, wm_w: u32, wm_h: u32, anchor: Anchor) -> (i32, i32) {
    let ow = output_w as i32;
    let oh = output_h as i32;
    let ww = wm_w as i32;
    let wh = wm_h as i32;
    match anchor {
        Anchor::TopLeft => (0, 0),
        Anchor::TopRight => (ow - ww, 0),
        Anchor::BottomLeft => (0, oh - wh),
        Anchor::BottomRight => (ow - ww, oh - wh),
        Anchor::Center => ((ow - ww) / 2, (oh - wh) / 2),
    }
}

/// 计算水印左上角的全部放置坐标。
/// 单点：锚点 + offset；平铺：以锚点 + offset 的对齐相位为起点铺满整个画布。
pub fn compute_watermark_positions(
    output_size: (u32, u32),
    wm_size: (u32, u32),
    anchor: Anchor,
    offset: Offset,
    tiling: Option<Tiling>,
) -> Vec<(i32, i32)> {
    let (base_x, base_y) = anchor_origin(output_size.0, output_size.1, wm_size.0, wm_size.1, anchor);
    // offset 正数向内、负数向外；Center 锚点按常规方向平移
    let (dir_x, dir_y) = match anchor {
        Anchor::TopLeft | Anchor::Center => (1, 1),
        Anchor::TopRight => (-1, 1),
        Anchor::BottomLeft => (1, -1),
        Anchor::BottomRight => (-1, -1),
    };
    let origin_x = base_x.saturating_add(offset.x * dir_x);
    let origin_y = base_y.saturating_add(offset.y * dir_y);

    let Some(t) = tiling else {
        return vec![(origin_x, origin_y)];
    };

    let step_x = wm_size.0.saturating_add(t.spacing_x).max(1) as i64;
    let step_y = wm_size.1.saturating_add(t.spacing_y).max(1) as i64;
    let out_w = output_size.0 as i64;
    let out_h = output_size.1 as i64;

    let start_x = (origin_x as i64).rem_euclid(step_x) - step_x;
    let start_y = (origin_y as i64).rem_euclid(step_y) - step_y;

    let ww_i = wm_size.0 as i64;
    let wh_i = wm_size.1 as i64;
    let mut positions = Vec::new();
    let mut y = start_y;
    while y < out_h {
        if y + wh_i > 0 {
            let mut x = start_x;
            while x < out_w {
                // 仅保留与画布有交集的平铺项
                if x + ww_i > 0 {
                    positions.push((x as i32, y as i32));
                }
                x += step_x;
            }
        }
        y += step_y;
    }
    positions
}

/// alpha 通道乘以不透明度系数（0.0–1.0）。
pub fn scale_alpha(img: &mut RgbaImage, opacity: f32) {
    let k = opacity.clamp(0.0, 1.0);
    if k >= 1.0 {
        return;
    }
    for p in img.pixels_mut() {
        p.0[3] = (p.0[3] as f32 * k).round().clamp(0.0, 255.0) as u8;
    }
}

/// 以图像中心为轴旋转任意角度（单位：度，顺时针），双线性插值。
pub fn rotate_rgba(src: &RgbaImage, angle_deg: f32) -> RgbaImage {
    if angle_deg.abs() < 0.01 {
        return src.clone();
    }
    let rad = angle_deg.to_radians();
    let (sin, cos) = rad.sin_cos();
    let sw = src.width() as f32;
    let sh = src.height() as f32;
    let nw = ((sw * cos.abs() + sh * sin.abs()) - 1e-3).ceil().max(1.0) as u32;
    let nh = ((sw * sin.abs() + sh * cos.abs()) - 1e-3).ceil().max(1.0) as u32;

    let mut dst = RgbaImage::new(nw, nh);
    let scx = (sw - 1.0) / 2.0;
    let scy = (sh - 1.0) / 2.0;
    let dcx = (nw as f32 - 1.0) / 2.0;
    let dcy = (nh as f32 - 1.0) / 2.0;

    for y in 0..nh {
        for x in 0..nw {
            let dx = x as f32 - dcx;
            let dy = y as f32 - dcy;
            // 逆向旋转得到源坐标
            let sx = cos * dx + sin * dy + scx;
            let sy = -sin * dx + cos * dy + scy;
            if sx < -1.0 || sy < -1.0 || sx > sw || sy > sh {
                continue;
            }
            dst.put_pixel(x, y, bilinear_sample(src, sx, sy));
        }
    }
    dst
}

fn bilinear_sample(src: &RgbaImage, x: f32, y: f32) -> Rgba<u8> {
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let mut acc = [0f32; 4];
    let mut wsum = 0f32;
    let weights = [
        (0, 0, (1.0 - fx) * (1.0 - fy)),
        (1, 0, fx * (1.0 - fy)),
        (0, 1, (1.0 - fx) * fy),
        (1, 1, fx * fy),
    ];
    for (dx, dy, w) in weights {
        if w <= 0.0 {
            continue;
        }
        let px = x0 + dx;
        let py = y0 + dy;
        if px < 0 || py < 0 || px >= src.width() as i32 || py >= src.height() as i32 {
            continue;
        }
        let p = src.get_pixel(px as u32, py as u32).0;
        let a = p[3] as f32 / 255.0;
        acc[0] += p[0] as f32 * a * w;
        acc[1] += p[1] as f32 * a * w;
        acc[2] += p[2] as f32 * a * w;
        acc[3] += p[3] as f32 * w;
        wsum += w;
    }
    if wsum <= 0.0 || acc[3] <= 0.0 {
        return Rgba([0, 0, 0, 0]);
    }
    let alpha_sum = acc[3];
    let color = |c: f32| (c * 255.0 / alpha_sum).round().clamp(0.0, 255.0) as u8;
    Rgba([
        color(acc[0]),
        color(acc[1]),
        color(acc[2]),
        (alpha_sum / wsum).round().clamp(0.0, 255.0) as u8,
    ])
}

/// 将水印按给定坐标叠加到画布（source-over）。
pub fn overlay_positions(canvas: &mut RgbaImage, wm: &RgbaImage, positions: &[(i32, i32)]) {
    for &(x, y) in positions {
        imageops::overlay(canvas, wm, x as i64, y as i64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offset(x: i32, y: i32) -> Offset {
        Offset { x, y }
    }

    #[test]
    fn anchor_origins_are_correct() {
        assert_eq!(anchor_origin(100, 80, 20, 10, Anchor::TopLeft), (0, 0));
        assert_eq!(anchor_origin(100, 80, 20, 10, Anchor::TopRight), (80, 0));
        assert_eq!(anchor_origin(100, 80, 20, 10, Anchor::BottomLeft), (0, 70));
        assert_eq!(anchor_origin(100, 80, 20, 10, Anchor::BottomRight), (80, 70));
        assert_eq!(anchor_origin(100, 80, 20, 10, Anchor::Center), (40, 35));
    }

    #[test]
    fn offsets_move_inward_for_positive_values() {
        let p = compute_watermark_positions((100, 80), (20, 10), Anchor::BottomRight, offset(5, 6), None);
        assert_eq!(p, vec![(75, 64)]);
        let p = compute_watermark_positions((100, 80), (20, 10), Anchor::TopLeft, offset(5, 6), None);
        assert_eq!(p, vec![(5, 6)]);
        let p = compute_watermark_positions((100, 80), (20, 10), Anchor::Center, offset(-2, 3), None);
        assert_eq!(p, vec![(38, 38)]);
    }

    #[test]
    fn anchors_use_dynamic_canvas_size_and_inward_offsets() {
        let canvas = (640, 360);
        let wm = (32, 18);
        let off = offset(5, 7);
        assert_eq!(
            compute_watermark_positions(canvas, wm, Anchor::TopLeft, off, None),
            vec![(5, 7)]
        );
        assert_eq!(
            compute_watermark_positions(canvas, wm, Anchor::TopRight, off, None),
            vec![(603, 7)]
        );
        assert_eq!(
            compute_watermark_positions(canvas, wm, Anchor::BottomLeft, off, None),
            vec![(5, 335)]
        );
        assert_eq!(
            compute_watermark_positions(canvas, wm, Anchor::BottomRight, off, None),
            vec![(603, 335)]
        );
        assert_eq!(
            compute_watermark_positions(canvas, wm, Anchor::Center, off, None),
            vec![(309, 178)]
        );

        // 画布尺寸变化后锚点按新宽高重新计算
        assert_eq!(
            compute_watermark_positions((200, 100), wm, Anchor::BottomLeft, off, None),
            vec![(5, 75)]
        );
        assert_eq!(
            compute_watermark_positions((200, 100), wm, Anchor::BottomRight, off, None),
            vec![(163, 75)]
        );
    }

    #[test]
    fn tiling_covers_canvas() {
        let tiling = Some(Tiling { spacing_x: 0, spacing_y: 0, angle: 0.0 });
        let p = compute_watermark_positions((100, 50), (20, 10), Anchor::TopLeft, offset(0, 0), tiling);
        // 起点相位对齐后与画布有交集的格点：x 5 列 (0..80)，y 5 行 (0..40)
        let xs: Vec<i32> = p.iter().map(|q| q.0).collect();
        let ys: Vec<i32> = p.iter().map(|q| q.1).collect();
        assert!(xs.contains(&0) && xs.contains(&80) && !xs.contains(&100));
        assert!(ys.contains(&0) && ys.contains(&40) && !ys.contains(&50));
        assert_eq!(p.len(), 5 * 5);
    }

    #[test]
    fn tiling_phase_follows_offset() {
        let tiling = Some(Tiling { spacing_x: 5, spacing_y: 5, angle: 0.0 });
        let p = compute_watermark_positions((50, 30), (10, 10), Anchor::TopLeft, offset(3, 0), tiling);
        let xs: Vec<i32> = p.iter().filter(|q| q.1 >= 0).map(|q| q.0).collect();
        assert_eq!(xs[0], 3);
        assert!(xs.contains(&18));
        assert!(xs.contains(&33));
        assert!(xs.contains(&48));
    }

    #[test]
    fn scale_alpha_multiplies() {
        let mut img = RgbaImage::from_pixel(2, 1, Rgba([10, 20, 30, 200]));
        scale_alpha(&mut img, 0.5);
        assert_eq!(img.get_pixel(0, 0).0, [10, 20, 30, 100]);
    }

    #[test]
    fn rotate_zero_angle_is_identity() {
        let img = RgbaImage::from_pixel(3, 2, Rgba([1, 2, 3, 255]));
        assert_eq!(rotate_rgba(&img, 0.0).dimensions(), (3, 2));
    }

    #[test]
    fn rotate_90_swaps_dimensions() {
        let mut img = RgbaImage::new(4, 2);
        for (x, _y, p) in img.enumerate_pixels_mut() {
            *p = Rgba([(x * 50) as u8, 0, 0, 255]);
        }
        let rotated = rotate_rgba(&img, 90.0);
        assert_eq!(rotated.dimensions(), (2, 4));
        // 中心颜色应保持不透明
        let center = rotated.get_pixel(1, 2).0;
        assert!(center[3] > 200);
    }
}