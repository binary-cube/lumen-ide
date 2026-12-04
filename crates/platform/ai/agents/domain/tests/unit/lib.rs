use super::*;

/// A launch shown as typed: the parts with spaces quoted, an empty one too.
#[test]
fn a_launch_reads_as_its_command() {
    let launch = Launch::new("claude", &["--resume", "abc"], Some(Path::new("/p")));
    assert_eq!(launch.display(), "claude --resume abc");
    assert_eq!(launch.cwd.as_deref(), Some(Path::new("/p")));
    let spaced = Launch::new("/Applications/My Agent/bin", &["--name", "two words", ""], None);
    assert_eq!(spaced.display(), "\"/Applications/My Agent/bin\" --name \"two words\" \"\"");
}

/// A planned agent is listed until a provider offers it; given twice, the last is kept.
#[test]
fn a_planned_agent_gives_way_to_its_provider() {
    #[derive(Debug)]
    struct Hosted;
    impl AgentProvider for Hosted {
        fn id(&self) -> &'static str {
            "planned-test-hosted"
        }
        fn name(&self) -> String {
            "Hosted".into()
        }
        fn icon(&self) -> &'static str {
            "x"
        }
        fn detect(&self) -> Option<AgentInstall> {
            None
        }
        fn sessions(&self, _root: &Path, _limit: usize) -> Vec<AgentSession> {
            Vec::new()
        }
        fn new_session(&self, root: &Path) -> Launch {
            Launch::new("x", &[], Some(root))
        }
        fn resume(&self, session: &AgentSession) -> Launch {
            Launch::new("x", &[], Some(&session.folder))
        }
    }
    let id = "planned-test-hosted";
    let both = vec![
        PlannedAgent { id, name: "Old", icon: "x" },
        PlannedAgent { id, name: "New", icon: "x" },
    ];
    let mine = planned(both.clone(), &[]);
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].name, "New");
    let hosted: Vec<Arc<dyn AgentProvider>> = by_id(vec![Arc::new(Hosted), Arc::new(Hosted)]);
    assert_eq!(hosted.len(), 1, "one per id");
    assert!(planned(both, &hosted).is_empty(), "offered by a provider: not planned");
}
