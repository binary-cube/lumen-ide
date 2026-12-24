//! The first exchange with a host: its greeting checked, the protocol agreed.

use super::*;

impl Connection {
    /// The greeting, then the connection's threads. The greeting's answer is waited for
    /// `wait` at most: past it the reader is made to stop (Unix: its read times out, and the
    /// socket is shut; Windows: its blocked read is cancelled) and nothing of it stays.
    pub(super) fn greet(
        stream: Stream,
        adapter: Option<Adapter>,
        wait: Duration,
    ) -> std::io::Result<Self> {
        // macOS: the frames' surfaces come on a Mach service of ours, named for this process.
        #[cfg(target_os = "macos")]
        let inbox = mach_ports::Inbox::check_in(&frames_service())?;
        #[cfg(target_os = "macos")]
        let mach_service = Some(inbox.name().to_owned());
        #[cfg(not(target_os = "macos"))]
        let mach_service = None;
        let hello = Hello { protocol: PROTOCOL, pid: std::process::id(), mach_service, adapter };
        let mut bytes = Vec::new();
        framing::write(&Command::Hello(hello), &mut bytes).map_err(std::io::Error::other)?;
        // The greeting's read ends by itself past its wait (a pipe on Windows takes none: its
        // read is cancelled instead).
        #[cfg(unix)]
        {
            use interprocess::local_socket::traits::Stream as _;
            stream.set_recv_timeout(Some(wait))?;
        }
        // One connection, read on one thread and written on the other (`&Stream` does both).
        let stream = Arc::new(stream);
        (&*stream).write_all(&bytes)?;
        let (told, welcomed) = mpsc::sync_channel::<Welcome>(1);
        let (go, started) = mpsc::sync_channel::<Reading>(1);
        let receive = Arc::clone(&stream);
        // Set when the greeting is given up on: the reader stops at its next look.
        let given_up = Arc::new(AtomicBool::new(false));
        let giving_up = Arc::clone(&given_up);
        // own thread: reads the engine's messages, for as long as it runs.
        #[allow(clippy::disallowed_methods)]
        let reader = std::thread::Builder::new()
            .name("web-engine-read".into())
            .spawn(move || read_all(receive, (told, started), giving_up))?;
        let Ok(welcome) = welcomed.recv_timeout(wait) else {
            given_up.store(true, Ordering::Release);
            give_up(&stream, reader);
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "the web engine didn't greet",
            ));
        };
        if welcome.protocol != PROTOCOL {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "the web engine speaks another protocol",
            ));
        }
        #[cfg(target_os = "macos")]
        let host = trusted(&stream, &welcome)?;
        #[cfg(not(target_os = "macos"))]
        trusted(&stream, &welcome)?;
        if adapter.is_some() && welcome.adapter != adapter {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "the web engine draws on another GPU",
            ));
        }
        tracing::info!(engine = %welcome.engine, host = welcome.pid, "the web engine joined");
        start(Greeted {
            stream,
            welcome,
            go,
            reader,
            #[cfg(target_os = "macos")]
            host,
            #[cfg(target_os = "macos")]
            inbox,
        })
    }
}

/// The reader's thread: the welcome read (given up on when told), then the engine's
/// messages for as long as it runs; once it ends, every page told its engine is gone.
fn read_all(
    receive: Arc<Stream>,
    (told, started): (mpsc::SyncSender<Welcome>, mpsc::Receiver<Reading>),
    giving_up: Arc<AtomicBool>,
) {
    let mut reader = Reader::default();
    let mut chunk = vec![0; READ_CHUNK];
    let greeting = Greeting { reader: &mut reader, chunk: &mut chunk, given_up: &giving_up };
    let Some(welcome) = read_welcome(&*receive, greeting) else {
        return;
    };
    // Greeted: from now on the host may stay silent as long as it likes.
    #[cfg(unix)]
    {
        use interprocess::local_socket::traits::Stream as _;
        if receive.set_recv_timeout(None).is_err() {
            return;
        }
    }
    if told.send(welcome).is_err() {
        return;
    }
    let Ok(reading) = started.recv() else { return };
    read_events(&*receive, (reader, chunk), &reading);
    reading.ending.end(Cause::Read);
    // The stream let go now (the writer holds it only while writing): it closes.
    drop(receive);
    // Every page told its engine is gone.
    let pages: Vec<(PageId, Sink)> =
        lock(&reading.sinks).iter().map(|(id, sink)| (*id, Arc::clone(sink))).collect();
    for (page, sink) in pages {
        sink(PageEvent::Event(Event::Crashed { page }));
    }
}

/// The writer's thread: the commands written in order, for as long as it runs (one that
/// can't be written skipped, the page it opened told it's gone).
fn write_commands(
    outgoing: mpsc::Receiver<Command>,
    send: std::sync::Weak<Stream>,
    (writing, broken): (Sinks, Arc<Ending>),
) {
    let mut bytes = Vec::new();
    for command in outgoing {
        if !broken.alive() {
            break;
        }
        bytes.clear();
        // One that can't be written (larger than a message may be): skipped, the page
        // it opened or loaded told it's gone; the others go on.
        if let Err(e) = framing::write(&command, &mut bytes) {
            tracing::warn!(error = %e, "a command to the web engine skipped");
            if let Some(page) = opened_by(&command)
                && let Some(sink) = lock(&writing).get(&page).cloned()
            {
                sink(PageEvent::Event(Event::Crashed { page }));
            }
            continue;
        }
        // The reader ended: the stream is closed.
        let Some(stream) = send.upgrade() else { break };
        // The connection broke: it's gone for every page (each made again).
        if (&*stream).write_all(&bytes).is_err() {
            broken.end(Cause::Write);
            break;
        }
        // An HTML page sent: the room it took let go.
        framing::release_excess(&mut bytes);
    }
}

/// A host that greeted, trusted: its stream, its welcome, the reader waiting to be told
/// where its messages go (macOS: the host's process and our ports' service).
struct Greeted {
    stream: Arc<Stream>,
    welcome: Welcome,
    go: mpsc::SyncSender<Reading>,
    reader: std::thread::JoinHandle<()>,
    #[cfg(target_os = "macos")]
    host: HostId,
    #[cfg(target_os = "macos")]
    inbox: mach_ports::Inbox,
}

/// The connection started with a host that greeted: its writer's thread, its ending, its
/// frames (macOS: its ports' thread), the reader told where its messages go.
fn start(greeted: Greeted) -> std::io::Result<Connection> {
    #[cfg(target_os = "macos")]
    let Greeted { stream, welcome, go, reader, host, inbox } = greeted;
    #[cfg(not(target_os = "macos"))]
    let Greeted { stream, welcome, go, reader } = greeted;
    let sinks: Sinks = Arc::default();
    let alive = Arc::new(AtomicBool::new(true));
    #[cfg(target_os = "macos")]
    let ports_waker = Arc::new(inbox.waker()?);
    #[cfg(target_os = "macos")]
    let wake: Arc<dyn Fn() + Send + Sync> = {
        let waker = Arc::clone(&ports_waker);
        Arc::new(move || waker.wake())
    };
    #[cfg(not(target_os = "macos"))]
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    let ending = Arc::new(Ending {
        alive: Arc::clone(&alive),
        stream: Arc::downgrade(&stream),
        wake: Arc::clone(&wake),
        #[cfg(windows)]
        threads: Mutex::new(Vec::new()),
    });
    let full = Arc::clone(&ending);
    let (commands, outgoing) =
        Commands::new(COMMANDS_KEPT, Arc::new(move || full.end(Cause::NotReading)));
    // Held only while a command is written: the reader holds the stream between.
    let send = Arc::downgrade(&stream);
    drop(stream);
    let (writing, broken) = (Arc::clone(&sinks), Arc::clone(&ending));
    // own thread: writes to the engine in order, for as long as it runs.
    #[allow(clippy::disallowed_methods)]
    let writer = std::thread::Builder::new()
        .name("web-engine-write".into())
        .spawn(move || write_commands(outgoing, send, (writing, broken)))?;
    #[cfg(windows)]
    {
        ending.threads.locked().extend([reader, writer]);
        // Ended before its threads were told: they're cancelled now.
        if !ending.alive() {
            cancel_later(std::mem::take(&mut *ending.threads.locked()));
        }
    }
    #[cfg(not(windows))]
    let _ = (reader, writer);
    #[cfg(target_os = "macos")]
    let arrivals = crate::frames::Arrivals::new(commands.clone(), wake);
    #[cfg(target_os = "macos")]
    receive_ports(PortsThread {
        inbox,
        waker: ports_waker,
        host,
        alive: Arc::clone(&alive),
        arrivals: arrivals.clone(),
    })?;
    let frames = Frames {
        commands: commands.clone(),
        #[cfg(target_os = "macos")]
        arrivals: arrivals.clone(),
    };
    let reading = Reading { frames, sinks: Arc::clone(&sinks), ending };
    go.send(reading).map_err(|_| std::io::Error::other("the web engine's reader ended"))?;
    Ok(Connection {
        commands,
        sinks,
        alive,
        next_page: AtomicU64::new(1),
        welcome,
        #[cfg(target_os = "macos")]
        arrivals,
    })
}
