/** How many of a record's children a Preview Card lists before "+N more". */
export const childLimit = 3;

/** The children a Preview Card lists, in order, and how many more there are. See docs/agents/design.md */
export function previewChildren(items: Array<string>): { shown: Array<string>; more: number } {
    return { shown: items.slice(0, childLimit), more: Math.max(0, items.length - childLimit) };
}
