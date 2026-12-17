import { useEffect, useState } from 'react';
import { ApiError, compareApi, type CompareLink } from '../../utils/api';
import { Button, Panel, Skeleton } from '../../redesign/ui';

const address = (code: string) => `${window.location.origin}/with/${code}`;

/** A member's own link: whoever opens it compares their chart with the member's. */
export function CompareLinkPanel() {
  const [link, setLink] = useState<CompareLink | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    let live = true;
    compareApi
      .link()
      .then((answer) => live && setLink(answer))
      .catch(() => live && setFailed('Your link did not load. Open this page again in a moment.'));
    return () => {
      live = false;
    };
  }, []);

  const run = async (work: () => Promise<CompareLink>) => {
    setBusy(true);
    setFailed(null);
    try {
      setLink(await work());
      setCopied(false);
    } catch (error) {
      // The server says what is missing: birth details, or a nick.
      setFailed(error instanceof ApiError && error.code ? error.message : 'That did not work. Try again in a moment.');
    } finally {
      setBusy(false);
    }
  };
  const copy = async (code: string) => {
    try {
      await navigator.clipboard.writeText(address(code));
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      /* The clipboard was refused: the address can be selected. */
    }
  };
  const send = async (code: string) => {
    try {
      await navigator.share({ title: 'Compare your chart with mine', url: address(code) });
    } catch {
      /* The sheet was closed. */
    }
  };

  return (
    <Panel data-settle className="flex flex-col items-start gap-5">
      <h2 className="font-display text-[28px] leading-tight text-ink md:text-[38px]">Your compare link</h2>
      <p className="max-w-[60ch] text-[17px] leading-relaxed text-ink-2">
        Send it to anyone. They enter their own birth in their browser and see how your two charts meet. They see your nick and never your birth details, and nothing of theirs is kept.
      </p>
      {!link && !failed && <Skeleton className="h-12 w-full max-w-[460px]" />}
      {link?.code && (
        <>
          <code className="max-w-full select-all break-all rounded-[12px] bg-mist px-4 py-3 text-[15px] text-ink">{address(link.code)}</code>
          <div className="flex flex-wrap items-center gap-x-6 gap-y-2">
            <Button icon={copied ? 'check' : 'copy'} onClick={() => void copy(link.code!)}>{copied ? 'Copied' : 'Copy the link'}</Button>
            {'share' in navigator && <Button variant="quiet" icon="share" onClick={() => void send(link.code!)}>Send</Button>}
            <Button variant="text" disabled={busy} onClick={() => void run(() => compareApi.makeLink(true))}>New link</Button>
            <Button
              variant="text"
              disabled={busy}
              onClick={() =>
                void run(async () => {
                  await compareApi.endLink();
                  return { success: true, code: null, read: 0 };
                })
              }
            >
              End it
            </Button>
          </div>
          <p className="text-[15px] text-ink-muted">
            {link.read === 0 ? 'Nobody has compared with you yet.' : link.read === 1 ? 'One comparison so far.' : `${link.read} comparisons so far.`} A new link ends the one you have sent.
          </p>
        </>
      )}
      {link && !link.code && (
        <Button icon="plus" disabled={busy} onClick={() => void run(() => compareApi.makeLink())}>
          Make my link
        </Button>
      )}
      {failed && <p role="alert" className="text-[15px] font-medium text-rose-ink">{failed}</p>}
    </Panel>
  );
}
