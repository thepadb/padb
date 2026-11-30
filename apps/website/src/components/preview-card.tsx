// A link to another record within a page, with a Preview Card of it on hover or focus. Never on grids, whose
// cards already show as much. See docs/agents/design.md
import { PreviewCard } from '@base-ui/react/preview-card';
import { cn } from 'cn';
import type * as React from 'react';
import { previewChildren } from '@/lib/preview';
import { Placeholder } from './sheet';
import { popoverSurface } from './ui/popover';

/** What a Preview Card shows of a record, by its kind. */
export type Preview = {
    name: string;
    /** Its status line (`statusLine`), or null when it has no Status History. */
    line: string | null;
} & (
    | {
          /** A Resort's children are its Parks then its Hotels, a Park's its Rides, in order; up to 3 are listed. */
          kind: 'resort' | 'park';
          children: Array<string>;
      }
    | {
          /** A Ride has no children, so its facts stand in for them. */
          kind: 'ride';
          park: string;
          manufacturer: string;
          category: string;
      }
);

const ruled = 'mt-2 border-t pt-2';

function Children({ names }: { names: Array<string> }) {
    const { shown, more } = previewChildren(names);
    if (shown.length === 0) {
        return null;
    }
    return (
        <ul className={cn(ruled, 'grid gap-0.5')}>
            {shown.map((name, position) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: names can recur, e.g. two Hotels
                <li key={position} className="truncate">
                    {name}
                </li>
            ))}
            {more > 0 && <li className="text-muted-foreground">+{more} more</li>}
        </ul>
    );
}

function RideFacts({ ride }: { ride: Extract<Preview, { kind: 'ride' }> }) {
    const facts = [
        { label: 'Park', value: ride.park },
        { label: 'Manufacturer', value: ride.manufacturer },
        { label: 'Category', value: ride.category },
    ];
    return (
        <dl className={cn(ruled, 'grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-0.5')}>
            {facts.map(fact => (
                <div key={fact.label} className="contents">
                    <dt className="text-muted-foreground">{fact.label}</dt>
                    <dd className="truncate">{fact.value}</dd>
                </div>
            ))}
        </dl>
    );
}

/**
 * A link that shows a Preview Card of its record while hovered, or focused by keyboard; Escape closes it. `render`
 * is the link itself, e.g. a `Link`. On touch it does nothing, and tapping follows the link.
 */
export function PreviewLink({
    preview,
    render,
    className,
    children,
}: {
    preview: Preview;
    render: React.ReactElement;
    className?: string;
    children: React.ReactNode;
}) {
    return (
        <PreviewCard.Root>
            <PreviewCard.Trigger render={render} className={className} delay={300}>
                {children}
            </PreviewCard.Trigger>
            <PreviewCard.Portal>
                <PreviewCard.Positioner sideOffset={8} collisionPadding={8} className="isolate z-50">
                    <PreviewCard.Popup
                        role="group"
                        aria-label={`Preview of ${preview.name}`}
                        className={cn(popoverSurface, 'p-3')}
                    >
                        <Placeholder name={preview.name} className="aspect-video w-full rounded-sm" />
                        <p className="mt-2 text-base leading-tight font-semibold break-words">{preview.name}</p>
                        {preview.line && <p className="mt-0.5 text-muted-foreground">{preview.line}</p>}
                        {preview.kind === 'ride' ? <RideFacts ride={preview} /> : <Children names={preview.children} />}
                    </PreviewCard.Popup>
                </PreviewCard.Positioner>
            </PreviewCard.Portal>
        </PreviewCard.Root>
    );
}
