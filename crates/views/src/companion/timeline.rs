//! Steps of an action that run later, on the companion's own clock. A new action interrupts
//! the steps of the previous one; blinks and other ambient steps are never interrupted.

use super::rig::Rig;

type Run = Box<dyn FnOnce(&mut Rig, &mut Timeline)>;
type Ready = Box<dyn Fn(&Rig) -> bool>;

struct Cue {
    at: f32,
    /// Runs once `ready` holds, or at this time anyway.
    deadline: f32,
    ready: Option<Ready>,
    part_of_action: bool,
    run: Run,
}

#[derive(Default)]
pub struct Timeline {
    now: f32,
    cues: Vec<Cue>,
}

impl Timeline {
    /// Seconds since the companion started.
    pub fn now(&self) -> f32 {
        self.now
    }

    /// Whether an action still has steps to run.
    pub fn busy(&self) -> bool {
        self.cues.iter().any(|cue| cue.part_of_action)
    }

    /// Drops the steps left of the current action.
    pub fn interrupt(&mut self) {
        self.cues.retain(|cue| !cue.part_of_action);
    }

    /// A step of the current action, `ms` from now.
    pub fn cue(&mut self, ms: f32, run: impl FnOnce(&mut Rig) + 'static) {
        self.push(ms, ms, None, true, Box::new(|rig, _| run(rig)));
    }

    /// A step of the current action, as soon as `ready` holds, and after `max_ms` anyway. It
    /// can cue the next steps, timed from when it runs.
    pub fn when(
        &mut self,
        max_ms: f32,
        ready: impl Fn(&Rig) -> bool + 'static,
        run: impl FnOnce(&mut Rig, &mut Timeline) + 'static,
    ) {
        self.push(0., max_ms, Some(Box::new(ready)), true, Box::new(run));
    }

    /// An ambient step, `ms` from now, that no action interrupts.
    pub fn after(&mut self, ms: f32, run: impl FnOnce(&mut Rig) + 'static) {
        self.push(ms, ms, None, false, Box::new(|rig, _| run(rig)));
    }

    pub fn advance(&mut self, dt: f32, rig: &mut Rig) {
        self.now += dt;
        let now = self.now;
        let mut i = 0;
        while i < self.cues.len() {
            let cue = &self.cues[i];
            let due = now >= cue.at
                && (now >= cue.deadline || cue.ready.as_ref().is_none_or(|ready| ready(rig)));
            if due {
                (self.cues.remove(i).run)(rig, self);
            } else {
                i += 1;
            }
        }
    }

    fn push(
        &mut self,
        ms: f32,
        deadline_ms: f32,
        ready: Option<Ready>,
        part_of_action: bool,
        run: Run,
    ) {
        self.cues.push(Cue {
            at: self.now + ms / 1000.,
            deadline: self.now + deadline_ms / 1000.,
            ready,
            part_of_action,
            run,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::companion::rig::Geometry;

    fn rig() -> Rig {
        Rig::compact(Geometry::new(&ui::Theme::dark().metrics), 0)
    }

    #[test]
    fn interrupting_keeps_ambient_steps() {
        let (mut timeline, mut rig) = (Timeline::default(), rig());
        timeline.cue(10., |rig| rig.eye_scale.jump(2.));
        timeline.after(10., |rig| rig.look_override = Some([1., 0.]));
        timeline.interrupt();
        assert!(!timeline.busy());
        timeline.advance(0.02, &mut rig);
        assert_eq!(rig.eye_scale.value(), 1.);
        assert_eq!(rig.look_override, Some([1., 0.]));
    }

    #[test]
    fn waits_for_its_condition_until_its_deadline() {
        let (mut timeline, mut rig) = (Timeline::default(), rig());
        timeline.when(100., |_| false, |rig, _| rig.eye_scale.jump(2.));
        timeline.advance(0.05, &mut rig);
        assert_eq!(rig.eye_scale.value(), 1.);
        timeline.advance(0.06, &mut rig);
        assert_eq!(rig.eye_scale.value(), 2.);
    }
}
