#[derive(Clone, Copy)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn covers(self, area: Self) -> bool {
        self.left <= area.left
            && self.right >= area.right
            && self.top <= area.top
            && self.bottom >= area.bottom
    }

    pub fn intersects(self, area: Self) -> bool {
        self.left < area.right
            && self.right > area.left
            && self.top < area.bottom
            && self.bottom > area.top
    }
}

pub fn fully_covered(area: Rect, windows: &[Rect]) -> bool {
    let mut edges = vec![area.left, area.right];
    for window in windows.iter().filter(|window| window.intersects(area)) {
        edges.extend([window.left.max(area.left), window.right.min(area.right)]);
    }
    edges.sort_unstable();
    edges.dedup();
    let mut spans = Vec::new();
    for strip in edges.windows(2) {
        spans.clear();
        spans.extend(
            windows
                .iter()
                .filter(|r| r.left <= strip[0] && r.right >= strip[1])
                .map(|r| (r.top, r.bottom)),
        );
        spans.sort_unstable();
        let mut covered_to = area.top;
        for &(start, end) in &spans {
            if start > covered_to {
                break;
            }
            covered_to = covered_to.max(end);
        }
        if covered_to < area.bottom {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_area_coverage_for_maximized_tiled_and_restored_windows() {
        let desktop = Rect::new(0, 0, 1920, 1040);
        assert!(fully_covered(desktop, &[Rect::new(-8, -8, 1928, 1048)]));
        let left = Rect::new(0, 0, 960, 1040);
        assert!(fully_covered(
            desktop,
            &[left, Rect::new(960, 0, 1920, 1040)]
        ));
        assert!(!fully_covered(
            desktop,
            &[left, Rect::new(961, 0, 1920, 1040)]
        ));
        assert!(!fully_covered(desktop, &[Rect::new(70, 0, 1920, 1040)]));
    }
}
