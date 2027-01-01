// Search operators are evaluated locally. Never forward storage state to the publisher.
export function filterPins(catalog, models, query) {
  const installed = new Set(models.map((m) => m.id));
  const words = query.trim().toLowerCase().split(/\s+/);
  return catalog.filter((m) => {
    const text = [m.name, m.repository, m.quantization, m.id, m.license]
      .join(" ")
      .toLowerCase();
    return words.every((word) => {
      if (word === "is:saved") return installed.has(m.sha256);
      if (word === "is:new") return !installed.has(m.sha256);
      if (word.startsWith("under:"))
        return m.size < Number(word.slice(6)) * 1e9;
      return text.includes(word);
    });
  });
}

export function sizeText(n) {
  return n >= 1e9 ? (n / 1e9).toFixed(2) + " GB" : Math.ceil(n / 1e6) + " MB";
}
