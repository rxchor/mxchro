//! Lifecycle of the persistent per-macro execution thread. No repositories or UI.
use super::*;

impl RepeatState {
    pub(super) fn cancel(&mut self) {
        self.active = false;
        self.generation = self.generation.wrapping_add(1);
    }

    fn running(&self, generation: u64) -> bool {
        self.active && !self.should_stop && self.generation == generation
    }
}

impl MacroInstance {
    pub(super) fn input_state(&self) -> MacroInputState {
        MacroInputState {
            mode: self.mode.clone(),
            block_original_event: self.block_original_event,
            ignore_injected_keys: self.ignore_injected_keys,
            enabled: Arc::clone(&self.input_enabled),
            repeat_state: Arc::clone(&self.repeat_state),
        }
    }

    pub fn enable(&mut self) {
        if self.enabled {
            return;
        }
        self.enabled = true;
        {
            let mut state = self.repeat_state.0.lock().unwrap();
            state.active = false;
            state.should_stop = false;
        }
        log::debug!("Enabling macro (vk={})", self.trigger_key);
        self.spawn_repeat_thread();
        self.input_enabled
            .store(self.executable(), Ordering::Release);
    }

    pub fn disable(&mut self) {
        self.enabled = false;
        self.input_enabled.store(false, Ordering::Release);
        log::debug!("Disabling macro (vk={})", self.trigger_key);
        self.stop_repeat_thread();
    }

    fn executable(&self) -> bool {
        self.steps.as_ref().is_some_and(|steps| !steps.is_empty())
    }

    pub(super) fn spawn_repeat_thread(&mut self) {
        if !self.executable() {
            return;
        }
        let mut handle = self.thread_handle.lock().unwrap();
        if handle.is_some() {
            log::trace!("Repeat thread already exists (vk={})", self.trigger_key);
            return;
        }
        let repeat_state = self.repeat_state.clone();
        let steps = Arc::clone(self.steps.as_ref().unwrap());
        let output = Arc::clone(&self.output);
        let mode = self.mode.clone();
        let trigger_key = self.trigger_key;
        log::info!(
            "Spawning repeat thread (vk={}, mode={:?})",
            trigger_key,
            mode
        );
        *handle = Some(std::thread::spawn(move || {
            let (lock, wake) = &*repeat_state;
            loop {
                let generation = {
                    let mut state = wake
                        .wait_while(lock.lock().unwrap(), |state| {
                            !state.active && !state.should_stop
                        })
                        .unwrap();
                    if state.should_stop {
                        break;
                    }
                    state.is_executing = true;
                    state.generation
                };
                while run_steps(
                    &steps,
                    &repeat_state,
                    generation,
                    output.as_ref(),
                    trigger_key,
                ) && mode != Mode::Once
                {}
                output.release_output(trigger_key);
                let mut state = lock.lock().unwrap();
                if state.generation == generation {
                    state.active = false;
                }
                state.is_executing = false;
            }
            log::debug!("Repeat thread terminated (vk={})", trigger_key);
        }));
    }

    pub(super) fn stop_repeat_thread(&mut self) {
        log::info!("Stopping repeat thread (vk={})", self.trigger_key);
        {
            let (lock, cvar) = &*self.repeat_state;
            let mut state = lock.lock().unwrap();
            state.cancel();
            state.should_stop = true;
            cvar.notify_one();
        }
        if let Some(handle) = self.thread_handle.lock().unwrap().take() {
            log::debug!(
                "Waiting for repeat thread to join (vk={})",
                self.trigger_key
            );
            let _ = handle.join();
            log::debug!(
                "Repeat thread joined successfully (vk={})",
                self.trigger_key
            );
        } else {
            log::trace!("No repeat thread to stop (vk={})", self.trigger_key);
        }
    }
}

fn run_steps(
    steps: &[Step],
    repeat_state: &(Mutex<RepeatState>, Condvar),
    generation: u64,
    output: &dyn InputBackend,
    owner: u16,
) -> bool {
    let (lock, wake) = repeat_state;
    if !lock.lock().unwrap().running(generation) {
        return false;
    }
    let interruptible = output.interruptible_sequences();
    for step in steps {
        if interruptible && !lock.lock().unwrap().running(generation) {
            return false;
        }
        match *step {
            Step::Wait(duration) if interruptible => {
                let state = lock.lock().unwrap();
                let (state, _) = wake
                    .wait_timeout_while(state, duration, |state| state.running(generation))
                    .unwrap();
                if !state.running(generation) {
                    return false;
                }
            }
            Step::Wait(duration) => std::thread::sleep(duration),
            Step::Key { code, press } => {
                if !output.emit(owner, code, press) {
                    return false;
                }
            }
        }
    }
    true
}
