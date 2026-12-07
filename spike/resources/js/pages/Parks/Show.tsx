// PROTOTYPE
import { Button } from "@/components/ui/button";
import type { PageProps } from "@/generated/pages";
import { parks } from "@/generated/routes";

export default function Show({ park, names }: PageProps<"Parks/Show">) {
  return (
    <main className="mx-auto max-w-2xl p-8">
      <h1 className="text-3xl font-semibold">{park.name}</h1>
      <p className="text-sm opacity-70">{park.country}</p>
      <a href={parks.show.url({ park: park.id })}>Permalink</a>
      <Button className="mt-4">Edit</Button>
      <h2 className="mt-6 font-medium">Name History</h2>
      <ul>{names.map((n) => <li key={n.position}>{n.name}</li>)}</ul>
    </main>
  );
}
