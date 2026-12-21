import type { ReactNode } from "react";

/** Brand gradient text; colors come from brand tokens so brand packs can restyle it. */
export function GradientText({ children }: { children: ReactNode }) {
  return (
    <span className="bg-gradient-to-r from-brand-from to-brand-to bg-clip-text text-transparent">{children}</span>
  );
}
