// Backend events for a component: every subscription ends with the component (L03), also
// one whose `listen` was still on its way when the component went.
import { backend, type EventName, type Events, type Unlisten } from "$api";

export type Handlers = { [E in EventName]?: (payload: Events[E]) => void };

/** Subscribes to the events in `handlers`; the returned function ends all of them. */
export function subscribe(handlers: Handlers): () => void {
  let stopped = false;
  const stops: Unlisten[] = [];
  for (const name of Object.keys(handlers) as EventName[]) {
    const handler = handlers[name] as (payload: Events[EventName]) => void;
    void backend.listen(name, handler).then(
      (stop) => (stopped ? stop() : stops.push(stop)),
      () => {},
    );
  }
  return () => {
    stopped = true;
    stops.splice(0).forEach((stop) => stop());
  };
}
