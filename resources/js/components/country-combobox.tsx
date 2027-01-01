import { Fragment } from 'react';
import { Combobox as ComboboxPrimitive } from '@base-ui/react';
import {
    Combobox,
    ComboboxContent,
    ComboboxEmpty,
    ComboboxGroup,
    ComboboxInput,
    ComboboxItem,
    ComboboxLabel,
    ComboboxList,
} from '@/components/ui/combobox';
import { countryGroups, flag } from '@/lib/country';

type Country = { value: string; label: string; group: string | null };
type Group = { name: string | null; items: Array<Country> };

// `{ value, label }`, so Base UI submits the code and shows the name
const groups: Array<Group> = countryGroups.map(({ name: group, countries }) => ({
    name: group,
    items: countries.map(({ code, name }) => ({ value: code, label: name, group })),
}));
const items = groups.flatMap(group => group.items);

function CountryItem({ item }: { item: Country }) {
    return (
        // Those in a group sit further in, so the group's end shows
        <ComboboxItem value={item} className={item.group ? 'pl-5' : undefined}>
            <span aria-hidden="true">{flag(item.value)}</span>
            {item.label}
        </ComboboxItem>
    );
}

/** Chooses a country by typing its name, with its flag beside it; the form gets its code, e.g. `FR`. The UK's countries sit under "United Kingdom", and typing that finds them. Starts on `defaultValue`'s code when given. */
export function CountryCombobox({
    name,
    defaultValue,
    autoFocus,
    inputRef,
    clearable,
}: {
    name?: string;
    defaultValue?: string;
    /** Focuses it on mounting, for a field opened by a button */
    autoFocus?: boolean;
    inputRef?: React.Ref<HTMLInputElement>;
    clearable?: boolean;
}) {
    const { contains } = ComboboxPrimitive.useFilter();
    return (
        <Combobox
            items={groups}
            filter={(item: Country, query) =>
                contains(item.label, query) || (item.group !== null && contains(item.group, query))
            }
            name={name}
            defaultValue={items.find(item => item.value === defaultValue) ?? null}
        >
            <ComboboxInput ref={inputRef} placeholder="Search countries" autoFocus={autoFocus} showClear={clearable} />
            <ComboboxContent>
                <ComboboxEmpty>No country found.</ComboboxEmpty>
                <ComboboxList>
                    {({ name: group, items }: Group) => {
                        const options = items.map(item => <CountryItem key={item.value} item={item} />);
                        return group ? (
                            <ComboboxGroup key={group} items={items}>
                                <ComboboxLabel>{group}</ComboboxLabel>
                                {options}
                            </ComboboxGroup>
                        ) : (
                            <Fragment key={items[0]?.value}>{options}</Fragment>
                        );
                    }}
                </ComboboxList>
            </ComboboxContent>
        </Combobox>
    );
}
