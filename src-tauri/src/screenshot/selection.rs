use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct RectPx {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

fn clamp(value: i32, min: i32, max: i32) -> i32 {
    value.max(min).min(max)
}

/// 将两点拖拽范围归一化为受限在画布内的像素矩形。
pub fn normalize_selection(
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    bounds_width: u32,
    bounds_height: u32,
) -> Option<RectPx> {
    let max_x = bounds_width as i32;
    let max_y = bounds_height as i32;
    let ax = clamp(x1, 0, max_x);
    let ay = clamp(y1, 0, max_y);
    let bx = clamp(x2, 0, max_x);
    let by = clamp(y2, 0, max_y);
    let left = ax.min(bx);
    let top = ay.min(by);
    let width = (ax - bx).unsigned_abs();
    let height = (ay - by).unsigned_abs();
    if width == 0 || height == 0 {
        return None;
    }
    Some(RectPx {
        x: left,
        y: top,
        width,
        height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_reverse_drag_and_clamps_bounds() {
        assert_eq!(
            normalize_selection(120, 80, 20, 10, 200, 100),
            Some(RectPx {
                x: 20,
                y: 10,
                width: 100,
                height: 70,
            })
        );
        assert_eq!(
            normalize_selection(-10, -5, 300, 400, 1920, 1080),
            Some(RectPx {
                x: 0,
                y: 0,
                width: 300,
                height: 400,
            })
        );
        assert_eq!(
            normalize_selection(-10, -5, 3000, 4000, 1920, 1080),
            Some(RectPx {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            })
        );
        assert_eq!(normalize_selection(10, 10, 10, 50, 100, 100), None);
        assert_eq!(normalize_selection(10, 10, 20, 10, 100, 100), None);
    }
}
