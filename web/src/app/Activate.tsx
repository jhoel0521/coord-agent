export type ActivateProps = { code: string };

export function Activate({ code }: ActivateProps) {
  return (
    <main className="mx-auto max-w-sm p-4">
      <h1 className="text-xl font-semibold">Conectar una PC</h1>
      <p className="font-mono">{code}</p>
    </main>
  );
}
