// Cada Web Worker roda numa thread separada do navegador, com sua própria
// cópia do módulo WebAssembly. Assim vários núcleos renderizam ao mesmo tempo.
//
// O worker recebe os parâmetros, renderiza as faixas de linhas que são dele
// e devolve cada faixa pronta para a página desenhar no <canvas>.

self.onmessage = async ({ data }) => {
  try {
    const instancia = await WebAssembly.instantiate(data.modulo, {});
    const wasm = instancia.exports;

    // `preparar` monta a cena em Rust e devolve onde os pixels ficam na memória.
    const ponteiro = wasm.preparar(
      data.cena, data.largura, data.altura,
      data.amostras, data.profundidade,
      data.angulo, data.abertura,
    ) >>> 0;

    const bytesPorLinha = data.largura * 4;

    // Faixas intercaladas: com 4 workers e faixas de 4 linhas, o worker 0 faz
    // as linhas 0–3, 16–19, 32–35...; o worker 1 faz 4–7, 20–23... e assim por diante.
    // Isso espalha o trabalho pesado e faz a imagem aparecer por igual.
    const passo = data.total * data.lote;
    for (let inicio = data.indice * data.lote; inicio < data.altura; inicio += passo) {
      const quantidade = Math.min(data.lote, data.altura - inicio);
      wasm.renderizar_linhas(inicio, quantidade);

      // Copia a faixa da memória do WebAssembly e envia sem cópia extra (transferable).
      const bytes = new Uint8ClampedArray(
        wasm.memory.buffer, ponteiro + inicio * bytesPorLinha, quantidade * bytesPorLinha,
      ).slice();
      self.postMessage({ tipo: "linhas", inicio, quantidade, bytes }, [bytes.buffer]);
    }

    self.postMessage({ tipo: "fim" });
  } catch (erro) {
    self.postMessage({ tipo: "erro", mensagem: String(erro) });
  }
};
