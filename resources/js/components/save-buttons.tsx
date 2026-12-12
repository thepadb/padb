import { Button } from '@/components/ui/button';
import { useHydrated } from '@/lib/use-hydrated';

/**
 * A failure of the whole save, above its buttons, as an alert, then Save, and Cancel when given. The buttons appear only
 * once hydrated: pressed before then, they would do nothing.
 */
export function SaveButtons({ failure, busy, onCancel }: { failure?: string; busy: boolean; onCancel?: () => void }) {
    const hydrated = useHydrated();
    return (
        <>
            <p role="alert" className="text-sm font-medium text-destructive empty:hidden">
                {failure}
            </p>
            <div className="flex flex-wrap gap-2">
                {hydrated && (
                    <>
                        {/* Focusable while it sends, so focus isn't dropped */}
                        <Button type="submit" disabled={busy} focusableWhenDisabled>
                            Save
                        </Button>
                        {onCancel && (
                            <Button variant="outline" onClick={onCancel}>
                                Cancel
                            </Button>
                        )}
                    </>
                )}
            </div>
        </>
    );
}
