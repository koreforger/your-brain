-- Keep a single row per thought even when several documents match.
-- The indexed searches are skipped for the unfiltered recent list.
WITH hits AS MATERIALIZED (
    SELECT d.thought_id, d.title, d.search_id,
           substr(snippet(documents_fts, 1, '', '', '…', 30), 1, 320) AS excerpt
    FROM documents_fts
    JOIN documents d ON d.search_id = documents_fts.rowid
    JOIN thoughts owner ON owner.id = d.thought_id
    WHERE ?3 <> '' AND owner.workspace_id = ?1 AND documents_fts MATCH ?4
),
first_hit AS (
    SELECT thought_id, min(search_id) AS first_id FROM hits GROUP BY thought_id
)
SELECT t.id, t.title, t.status, coalesce(t.last_opened_at, t.created_at),
       coalesce(h.excerpt, substr(d.markdown, 1, 320), ''),
       coalesce(h.title, d.title, ''), t.description
FROM thoughts t
LEFT JOIN layout_panels p ON p.thought_id = t.id AND p.slot = 0
LEFT JOIN documents d ON d.id = p.document_id AND d.thought_id = t.id
LEFT JOIN first_hit f ON f.thought_id = t.id
LEFT JOIN hits h ON h.search_id = f.first_id
WHERE t.workspace_id = ?1 AND (?2 OR t.status <> 'DONE')
  AND (?3 = '' OR instr(lower(t.title), lower(?3)) > 0
       OR t.search_id IN (SELECT rowid FROM thoughts_fts WHERE thoughts_fts MATCH ?4)
       OR f.first_id IS NOT NULL)
ORDER BY t.pin_position IS NULL, t.pin_position, t.last_opened_at DESC, t.created_at DESC, t.search_id DESC
