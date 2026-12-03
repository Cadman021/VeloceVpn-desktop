import { useCallback, useRef, useState } from "react";

export function useToast() {
  const [toast, setToast] = useState({ msg: "", type: "info", show: false });
  const timerRef = useRef(null);

  const showToast = useCallback((msg, type = "info", duration = 2200) => {
    clearTimeout(timerRef.current);
    setToast({ msg, type, show: true });
    timerRef.current = setTimeout(() => {
      setToast((t) => ({ ...t, show: false }));
    }, duration);
  }, []);

  return { toast, showToast };
}
