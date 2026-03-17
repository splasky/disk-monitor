pub mod disk;

pub trait Collector {
    fn collect(&self);
}