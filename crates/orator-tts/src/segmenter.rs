/// Segmenta tokens en streaming en cláusulas pronunciables para minimizar la latencia TTS.
pub struct ClauseSegmenter {
    buffer: String,
    min_chars: usize,
}

impl ClauseSegmenter {
    pub fn new(min_chars: usize) -> Self {
        Self {
            buffer: String::new(),
            min_chars,
        }
    }

    /// Agrega un fragmento de texto del LLM y devuelve las cláusulas listas para sintetizar.
    pub fn push_token(&mut self, token: &str) -> Vec<String> {
        self.buffer.push_str(token);
        let mut ready = Vec::new();

        while let Some(split_idx) = self.find_split_point() {
            let clause: String = self.buffer.drain(..=split_idx).collect();
            let trimmed = clause.trim();
            if !trimmed.is_empty() {
                ready.push(trimmed.to_string());
            }
        }

        ready
    }

    /// Vacía el texto restante al finalizar el turno del LLM.
    pub fn flush(&mut self) -> Option<String> {
        let trimmed = self.buffer.trim().to_string();
        self.buffer.clear();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    }

    fn find_split_point(&self) -> Option<usize> {
        let mut char_count = 0usize;
        for (byte_idx, ch) in self.buffer.char_indices() {
            char_count += 1;
            let is_strong = ".?!\n".contains(ch);
            let is_soft = ",;:".contains(ch);

            if is_strong && char_count >= 2 {
                return Some(byte_idx);
            }
            if is_soft && char_count >= self.min_chars {
                return Some(byte_idx);
            }
        }
        None
    }
}
