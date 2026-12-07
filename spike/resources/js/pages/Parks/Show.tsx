import { Button } from "@/components/ui/button";
// PROTOTYPE
type Park = { id: string; name: string; country: string };
type ParkName = { id: number; position: number; name: string; first_used_precision: string | null };

export default function Show({ park, names }: { park: Park; names: ParkName[] }) {
  return (
    <main className="mx-auto max-w-2xl p-8">
      <h1 className="text-3xl font-semibold">{park.name}</h1>
      <p className="text-sm opacity-70">{park.country}</p>
      <h2 className="mt-6 font-medium">Name History</h2>
      <Button className="mt-4">Edit</Button>
      <ul>{names.map((n) => <li key={n.id}>{n.name}</li>)}</ul>
    </main>
  );
}
