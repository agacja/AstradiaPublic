import { useState } from 'react';
import { shareCard, type ShareCard } from '../utils/share-card';
import { Button, type ButtonProps } from '../redesign/ui';

/** Hands something to the visitor's own apps as a picture, or saves it where the browser cannot. */
export function ShareButton({ card, name, label = 'Share as a picture', ...rest }: { card: ShareCard; name?: string; label?: string } & Omit<ButtonProps, 'onClick' | 'children'>) {
  const [saved, setSaved] = useState(false);
  return (
    <Button icon="share" {...rest} onClick={() => void shareCard(card, name).then((done) => setSaved(done === 'saved'))}>
      {saved ? 'Saved to your downloads' : label}
    </Button>
  );
}
