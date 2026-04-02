pub mod disk;
pub mod fs;
pub mod health;

#[allow(dead_code)]
pub trait Collector {
    fn collect(&self);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestCollector {
        called: std::sync::atomic::AtomicBool,
    }

    impl TestCollector {
        fn new() -> Self {
            Self {
                called: std::sync::atomic::AtomicBool::new(false),
            }
        }
    }

    impl Collector for TestCollector {
        fn collect(&self) {
            self.called.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    #[test]
    fn test_collector_trait_object() {
        let collector = TestCollector::new();
        collector.collect();
        assert!(collector.called.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[test]
    fn test_collector_trait_new_instance() {
        let _collector = TestCollector::new();
    }
}
