// The sheet's text styles, shared so every page reads the same. See docs/agents/design.md

/** A page's `h1`. */
export const pageHeading = 'text-2xl font-semibold sm:text-3xl';

/** A section's `h2` on a sheet. */
export const sectionHeading = 'text-sm font-semibold';

/** A link in running text: teal and underlined, so it never relies on colour alone. */
export const textLink = 'text-primary underline underline-offset-2 hover:decoration-2';

/** At least 44px tall below `lg`, where people tap; the desktop's own height from `lg`. */
export const touchHeight = 'min-h-11 lg:min-h-0';

/** A link standing on its own, e.g. a breadcrumb, with `textLink`: a 44px touch target below `lg`. */
export const touchTarget = `${touchHeight} inline-flex min-w-11 items-center lg:min-w-0`;

/** A quiet note, e.g. for a section with no data yet. */
export const quietNote = 'text-sm text-muted-foreground';

/** Dense text for tables and chips on a sheet, a step below `text-sm`. */
export const compactText = 'text-[13px]';
