/// Rechteck in Seitenpunkten, Ursprung oben links.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Rect {
    pub fn union(self, o: Rect) -> Rect {
        Rect {
            left: self.left.min(o.left),
            top: self.top.min(o.top),
            right: self.right.max(o.right),
            bottom: self.bottom.max(o.bottom),
        }
    }
    pub fn intersects(&self, o: &Rect) -> bool {
        self.left < o.right && self.right > o.left && self.top < o.bottom && self.bottom > o.top
    }
    pub fn within(self, w: f32, h: f32) -> Rect {
        Rect { left: self.left.max(0.0), top: self.top.max(0.0), right: self.right.min(w), bottom: self.bottom.min(h) }
    }
    pub fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }
    pub fn key(&self) -> [u32; 4] {
        [self.left.to_bits(), self.top.to_bits(), self.right.to_bits(), self.bottom.to_bits()]
    }
}

/// Wort oder Textstück mit Position.
#[derive(Clone, Debug)]
pub struct Segment {
    pub text: String,
    pub rect: Rect,
}

/// Zeilen aus Segmenten in Lesereihenfolge.
pub type Lines = Vec<Vec<Segment>>;
