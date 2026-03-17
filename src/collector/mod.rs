pub mod disk;

#[allow(dead_code)]
pub trait Collector {
    fn collect(&self);
}
