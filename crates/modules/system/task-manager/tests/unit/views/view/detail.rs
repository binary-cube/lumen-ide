use super::*;
use crate::views::view::tests::manager;

fn stat(metric: Metric, label: &str) -> super::super::texts::Stat {
    super::super::texts::Stat {
        metric: Some(metric),
        label: label.to_owned(),
        ..Default::default()
    }
}

/// A chart draws only what the part reports: the I/O chart of a part writing to disk alone
/// has its disk and no nameless network line; one reporting both has both, in order; one
/// reporting neither, nothing.
#[test]
fn a_chart_draws_only_what_its_part_reports() {
    let mut view = manager();
    let io = (Metric::Net, Some(Metric::Disk));
    view.texts.detail.stats = vec![stat(Metric::Cpu, "CPU"), stat(Metric::Disk, "Disk")];
    assert_eq!(view.drawn(io).metrics(), [Metric::Disk]);
    assert_eq!(view.drawn((Metric::Cpu, None)).metrics(), [Metric::Cpu]);
    view.texts.detail.stats.push(stat(Metric::Net, "Network"));
    assert_eq!(view.drawn(io).metrics(), [Metric::Net, Metric::Disk]);
    view.texts.detail.stats.clear();
    assert!(view.drawn(io).metrics().is_empty());
}
