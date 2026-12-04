//! The questions asked of the server and their answers: a position's, a request sent and cancelled, its replies read as locations, hierarchy items, edits, code actions; what is written to it.

use super::*;

impl Driver {
    /// Where byte `offset` of `doc` is for the server (its URI, the position, its text).
    pub(super) fn at(
        &self,
        doc: DocumentId,
        offset: usize,
    ) -> Result<(String, Position, Arc<Lines>), String> {
        let d = self.docs.get(&doc).ok_or("not open")?;
        let lines = d.mirror.shared();
        Ok((d.uri.clone(), lines.position(offset, self.encoding), lines))
    }

    pub(super) fn position_request(
        &self,
        (doc, offset): (DocumentId, usize),
        (method, extra): (&'static str, Value),
    ) -> Result<Prepared, String> {
        let (uri, position, lines) = self.at(doc, offset)?;
        let mut params = json!({"textDocument": {"uri": uri}, "position": position.to_value()});
        if let (Value::Object(params), Value::Object(extra)) = (&mut params, extra) {
            params.extend(extra);
        }
        Ok(Prepared { method, params, lines: Some(lines) })
    }

    pub(super) fn ask(&mut self, ask: Ask) {
        let Ask { token, feature, slot, build, answer, timeout } = ask;
        if !self.ready() || feature.is_some_and(|f| !self.capabilities.supports(f)) {
            return; // The reply is gone.
        }
        // The answer is about what the editor has: everything sent first.
        self.flush();
        // A newer question of its kind: the older one is stale.
        if let Some(slot) = slot
            && let Some(old) =
                self.pending.iter().find(|(_, p)| p.slot == Some(slot)).map(|(id, _)| *id)
        {
            self.cancel(old);
        }
        let prepared = match build(self) {
            Ok(prepared) => prepared,
            Err(why) => {
                answer(Err(why), None, self);
                return;
            }
        };
        // Nothing to ask (an action carrying its edit): answered with what it has.
        if prepared.method.is_empty() {
            answer(Ok(prepared.params), prepared.lines, self);
            return;
        }
        let id = self.request(prepared, timeout, answer);
        if let Some(p) = self.pending.get_mut(&id) {
            p.slot = slot;
            p.token = Some(token);
        }
    }

    /// Sends a request; `answer` gets its answer (dropped: never, the reply gone).
    pub(super) fn request(&mut self, prepared: Prepared, timeout: Duration, answer: Answer) -> i64 {
        let id = self.next();
        let now = Instant::now();
        let timeout = if timeout.is_zero() { self.config.timeouts.request } else { timeout };
        self.write(&Message::Request {
            id: Id::Number(id),
            method: prepared.method.into(),
            params: prepared.params,
        });
        self.status.requested(now);
        self.pending.insert(
            id,
            Pending {
                method: prepared.method,
                sent: now,
                deadline: Some(now + timeout),
                slot: None,
                token: None,
                lines: prepared.lines,
                answer: Some(answer),
            },
        );
        id
    }

    /// Request `id` isn't wanted any more: the server is told, its answer dropped.
    pub(super) fn cancel(&mut self, id: i64) {
        if self.pending.remove(&id).is_some() {
            self.notify("$/cancelRequest", json!({"id": id}));
        }
    }

    pub(super) fn locations(&mut self, value: &Value) -> Vec<ServedLocation> {
        convert::locations(value, &mut DriverTexts::new(&self.docs), self.encoding)
    }

    /// A server's hierarchy type, as kept between its requests.
    pub(super) fn hierarchy_item(&mut self, raw: Value) -> Option<HierarchyItem> {
        let place =
            convert::hierarchy_place(&raw, &mut DriverTexts::new(&self.docs), self.encoding)?;
        Some(HierarchyItem { raw, place })
    }

    pub(super) fn workspace_edit(&mut self, value: &Value) -> WorkspaceChange {
        convert::workspace_edit(value, &mut DriverTexts::new(&self.docs), self.encoding)
    }

    /// A code action (resolved) run: its edit; its command, the server runs.
    pub(super) fn run_code_action(&mut self, action: &Value) -> WorkspaceChange {
        let change = action.get("edit").map(|e| self.workspace_edit(e)).unwrap_or_default();
        // A command alone (`{title, command: "x", arguments}`), or an action's.
        let command = match action.get("command") {
            Some(Value::String(name)) => Some(
                json!({"command": name, "arguments": action.get("arguments").cloned().unwrap_or(json!([]))}),
            ),
            Some(Value::Object(c)) => Some(
                json!({"command": c.get("command"), "arguments": c.get("arguments").cloned().unwrap_or(json!([]))}),
            ),
            _ => None,
        };
        if let Some(params) = command {
            let prepared = Prepared { method: "workspace/executeCommand", params, lines: None };
            self.request(prepared, Duration::ZERO, Box::new(|_, _, _| {}));
        }
        change
    }

    pub(super) fn next(&mut self) -> i64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub(super) fn write(&mut self, message: &Message) {
        let Some(instance) = &self.instance else { return };
        let value = message.to_value();
        let mut bytes = Vec::new();
        if jsonrpc::write_message(&mut bytes, &value).is_ok() {
            if self.config.trace.load(Ordering::Relaxed) {
                self.status.log(format!("→ {}", traced(&self.status.redacted(&value.to_string()))));
            }
            let _ = instance.writer.send(bytes);
        }
    }

    pub(super) fn notify(&mut self, method: &str, params: Value) {
        self.write(&Message::Notification { method: method.into(), params });
    }

    pub(super) fn respond(&mut self, id: Id, result: Result<Value, ResponseError>) {
        self.write(&Message::Response { id, result });
    }
}
