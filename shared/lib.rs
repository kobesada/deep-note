pub mod midi;

#[derive(Clone, Copy, Default, Debug)]
pub struct Sample {
    pub left: f32,
    pub right: f32,
}
