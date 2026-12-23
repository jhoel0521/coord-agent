import { motion, useReducedMotion } from 'motion/react';
import type { ReactNode } from 'react';

/** Elemento de lista que entra y sale con un movimiento breve. Úselo dentro de `<AnimatePresence initial={false}>`. */
export function Item({ children, className }: { children: ReactNode; className?: string }) {
  const still = useReducedMotion();
  return (
    <motion.li
      className={className}
      initial={still ? false : { opacity: 0, y: 6 }}
      animate={{ opacity: 1, y: 0 }}
      exit={still ? { opacity: 0, transition: { duration: 0 } } : { opacity: 0, y: -6 }}
      transition={{ duration: still ? 0 : 0.18 }}
    >
      {children}
    </motion.li>
  );
}
