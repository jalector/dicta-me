import { useEffect, useRef, type ReactNode } from "react";

/**
 * Título de un paso. Recibe el foco al aparecer: el botón que llevó hasta aquí ya no
 * existe, y así se sigue con el teclado desde el principio del paso.
 */
export function StepTitle({ children }: { children: ReactNode }) {
  const title = useRef<HTMLHeadingElement>(null);

  useEffect(() => {
    title.current?.focus();
  }, []);

  return (
    <h1 ref={title} className="welcome-title" tabIndex={-1}>
      {children}
    </h1>
  );
}
