import { Component, type ReactNode } from 'react';
import { Button } from '../redesign/ui/Button';

interface Props {
  /** The screen being shown. Moving to another screen clears the fault. */
  screen: string;
  children: ReactNode;
}

interface State {
  failed: boolean;
  screen: string;
}

/**
 * Keeps a fault in one screen from taking the whole app with it.
 *
 * When a screen throws while it renders and nothing catches it, React removes
 * everything: the member is left with a blank page and no menu to leave by.
 * This catches the fault around the screen only. The menu and the other
 * screens keep working, and the screen that failed says so and offers a reload.
 */
export class ScreenErrorBoundary extends Component<Props, State> {
  constructor(props: Props) {
    super(props);
    this.state = { failed: false, screen: props.screen };
  }

  static getDerivedStateFromError(): Partial<State> {
    return { failed: true };
  }

  static getDerivedStateFromProps(props: Props, state: State): Partial<State> | null {
    // A different screen has not failed: give it a fresh start.
    return props.screen === state.screen ? null : { failed: false, screen: props.screen };
  }

  render() {
    if (!this.state.failed) return this.props.children;
    return (
      <div role="alert" className="mx-auto flex w-full max-w-[1120px] flex-col items-start gap-4 rounded-[24px] border border-line bg-vellum p-5 md:p-7">
        <p className="text-[18px] font-semibold text-ink">Something went wrong on this screen.</p>
        <p className="text-[16px] leading-relaxed text-ink-2">The rest of the app still works. Reload to try this screen again.</p>
        <Button variant="quiet" icon="refresh" onClick={() => window.location.reload()}>
          Reload
        </Button>
      </div>
    );
  }
}
