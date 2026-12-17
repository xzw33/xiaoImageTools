use crate::contract::{CellSize, LayoutConfig};
use crate::error::CompositeError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridLayout {
    pub rows: u32,
    pub cols: u32,
    pub cell_width: u32,
    pub cell_height: u32,
    pub gap: u32,
    pub padding: u32,
    pub canvas_width: u32,
    pub canvas_height: u32,
    /// 每个输入图左上角在画布中的位置（按行优先）
    pub positions: Vec<(u32, u32)>,
}

/// 纯数学：根据输入图尺寸与布局配置计算画布尺寸与每个单元格位置。
pub fn compute_layout(
    input_sizes: &[(u32, u32)],
    config: &LayoutConfig,
) -> Result<GridLayout, CompositeError> {
    if input_sizes.is_empty() {
        return Err(CompositeError::layout_invalid("inputs must not be empty"));
    }
    if config.columns == 0 {
        return Err(CompositeError::layout_invalid("columns must be >= 1"));
    }
    if input_sizes.iter().any(|&(w, h)| w == 0 || h == 0) {
        return Err(CompositeError::layout_invalid("input image has zero size"));
    }

    let count = input_sizes.len() as u32;
    let cols = config.columns.min(count);
    let rows = count.div_ceil(cols);

    let (mut cell_w, mut cell_h) = match config.cell_size {
        Some(CellSize { width, height }) => {
            if width == 0 || height == 0 {
                return Err(CompositeError::layout_invalid("cell size must be positive"));
            }
            (width, height)
        }
        None => (
            input_sizes.iter().map(|s| s.0).max().unwrap_or(1),
            input_sizes.iter().map(|s| s.1).max().unwrap_or(1),
        ),
    };

    let mut gap = config.gap;
    let mut padding = config.padding;

    let natural_w = padding as u64 * 2
        + cols as u64 * cell_w as u64
        + (cols as u64 - 1) * gap as u64;
    if let Some(target_w) = config.target_width {
        if target_w == 0 {
            return Err(CompositeError::layout_invalid("target width must be > 0"));
        }
        let scale = target_w as f64 / natural_w as f64;
        cell_w = ((cell_w as f64 * scale).round() as u64).max(1) as u32;
        cell_h = ((cell_h as f64 * scale).round() as u64).max(1) as u32;
        gap = ((gap as f64 * scale).round() as u64) as u32;
        padding = ((padding as f64 * scale).round() as u64) as u32;
    }

    let canvas_w = padding as u64 * 2
        + cols as u64 * cell_w as u64
        + (cols as u64 - 1) * gap as u64;
    let canvas_h = padding as u64 * 2
        + rows as u64 * cell_h as u64
        + (rows as u64 - 1) * gap as u64;

    if canvas_w > u32::MAX as u64 || canvas_h > u32::MAX as u64 {
        return Err(CompositeError::layout_invalid("canvas dimensions overflow"));
    }
    // 防止异常配置导致巨量内存分配（超过约 1.5 亿像素）
    if canvas_w.saturating_mul(canvas_h) > 150_000_000 {
        return Err(CompositeError::layout_invalid(
            "canvas is too large (over 150 megapixels)",
        ));
    }

    let mut positions = Vec::with_capacity(input_sizes.len());
    for i in 0..count {
        let r = i / cols;
        let c = i % cols;
        let x = padding + c * (cell_w + gap);
        let y = padding + r * (cell_h + gap);
        positions.push((x, y));
    }

    Ok(GridLayout {
        rows,
        cols,
        cell_width: cell_w,
        cell_height: cell_h,
        gap,
        padding,
        canvas_width: canvas_w as u32,
        canvas_height: canvas_h as u32,
        positions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::FitMode;

    fn cfg() -> LayoutConfig {
        LayoutConfig {
            columns: 3,
            gap: 8,
            padding: 16,
            fit: FitMode::Contain,
            cell_size: None,
            target_width: None,
        }
    }

    #[test]
    fn derives_cell_from_max_input_size() {
        let layout = compute_layout(&[(100, 80), (120, 60), (90, 90)], &cfg()).unwrap();
        assert_eq!(layout.cols, 3);
        assert_eq!(layout.rows, 1);
        assert_eq!(layout.cell_width, 120);
        assert_eq!(layout.cell_height, 90);
        // 16*2 + 3*120 + 2*8 = 408
        assert_eq!(layout.canvas_width, 408);
        // 16*2 + 90 = 122
        assert_eq!(layout.canvas_height, 122);
        assert_eq!(layout.positions, vec![(16, 16), (144, 16), (272, 16)]);
    }

    #[test]
    fn wraps_rows_and_caps_columns_to_count() {
        let mut c = cfg();
        c.columns = 4;
        let layout = compute_layout(&[(10, 10), (10, 10), (10, 10)], &c).unwrap();
        assert_eq!(layout.cols, 3);
        assert_eq!(layout.rows, 1);

        let c2 = LayoutConfig { columns: 2, gap: 4, padding: 0, ..cfg() };
        let layout = compute_layout(&[(10, 20), (30, 40), (50, 60)], &c2).unwrap();
        assert_eq!(layout.cols, 2);
        assert_eq!(layout.rows, 2);
        assert_eq!(layout.cell_width, 50);
        assert_eq!(layout.cell_height, 60);
        // canvas: 2*50 + 4 = 104, 2*60 + 4 = 124
        assert_eq!((layout.canvas_width, layout.canvas_height), (104, 124));
        assert_eq!(layout.positions, vec![(0, 0), (54, 0), (0, 64)]);
    }

    #[test]
    fn explicit_cell_size_is_used() {
        let mut c = cfg();
        c.columns = 2;
        c.cell_size = Some(CellSize { width: 200, height: 100 });
        let layout = compute_layout(&[(10, 10), (10, 10), (10, 10), (10, 10)], &c).unwrap();
        assert_eq!(layout.rows, 2);
        assert_eq!(layout.cell_width, 200);
        assert_eq!(layout.cell_height, 100);
        // width: 32 + 400 + 8 = 440; height: 32 + 200 + 8 = 240
        assert_eq!((layout.canvas_width, layout.canvas_height), (440, 240));
    }

    #[test]
    fn target_width_scales_proportionally() {
        let mut c = cfg();
        c.columns = 2;
        c.gap = 10;
        c.padding = 20;
        c.cell_size = Some(CellSize { width: 100, height: 50 });
        // natural: 40 + 200 + 10 = 250
        c.target_width = Some(500);
        let layout = compute_layout(&[(10, 10), (10, 10)], &c).unwrap();
        assert_eq!(layout.cell_width, 200);
        assert_eq!(layout.cell_height, 100);
        assert_eq!(layout.gap, 20);
        assert_eq!(layout.padding, 40);
        assert_eq!(layout.canvas_width, 500);
        assert_eq!(layout.canvas_height, 180);
    }

    #[test]
    fn invalid_inputs_are_rejected() {
        let c = cfg();
        assert!(compute_layout(&[], &c).is_err());
        let mut bad = cfg();
        bad.columns = 0;
        assert!(compute_layout(&[(10, 10)], &bad).is_err());
        assert!(compute_layout(&[(0, 10)], &c).is_err());
        let mut bad_cell = cfg();
        bad_cell.cell_size = Some(CellSize { width: 0, height: 10 });
        assert!(compute_layout(&[(10, 10)], &bad_cell).is_err());
        let mut zero_target = cfg();
        zero_target.target_width = Some(0);
        assert!(compute_layout(&[(10, 10)], &zero_target).is_err());
    }
}
