// Cada Web Worker roda numa thread separada do navegador, com sua própria
// cópia do módulo WebAssembly. Assim vários núcleos renderizam ao mesmo tempo.
//
// O worker é criado uma vez só e atende vários pedidos de renderização.
// Para cada pedido, ele renderiza as faixas de linhas que são dele em
// *passadas*: primeiro 1 amostra por pixel (rápido e granulado), depois mais
// 1, 2, 4, 8... A cada passada a imagem fica mais nítida.

// Instância do WebAssembly, criada quando a página manda o módulo compilado.
let pronto = null;
// Id do pedido mais recente. Um pedido antigo para assim que percebe que mudou.
let pedidoAtual = 0;

// "Respiro": pausa o laço por um instante para o worker ler as mensagens que
// chegaram (por exemplo, um pedido novo porque o usuário mexeu na câmera).
// Um MessageChannel é bem mais rápido que setTimeout(0) para isso.
const canal = new MessageChannel();
let continuar = null;
canal.port1.onmessage = () => continuar();
const respirar = () =>
  new Promise((resolve) => {
    continuar = resolve;
    canal.port2.postMessage(null);
  });

self.onmessage = async ({ data }) => {
  if (data.tipo === "modulo") {
    pronto = WebAssembly.instantiate(data.modulo, {}).then((instancia) => instancia.exports);
  } else if (data.tipo === "renderizar") {
    pedidoAtual = data.id;
    try {
      await renderizar(data);
    } catch (erro) {
      self.postMessage({ tipo: "erro", id: data.id, mensagem: String(erro) });
    }
  }
};

// Divide o total de amostras em passadas: 1, 1, 2, 4, 8... (a última completa o total).
function passadas(total) {
  const lista = [];
  let feitas = 0;
  let proxima = 1;
  while (feitas < total) {
    const n = Math.min(proxima, total - feitas);
    lista.push(n);
    feitas += n;
    if (lista.length > 1) proxima *= 2;
  }
  return lista;
}

async function renderizar(d) {
  const wasm = await pronto;
  if (d.id !== pedidoAtual) return;

  // Faixas intercaladas: com 4 workers e faixas de 4 linhas, o worker 0 faz
  // as linhas 0–3, 16–19, 32–35...; o worker 1 faz 4–7, 20–23... e assim por diante.
  // Isso espalha o trabalho pesado e faz a imagem aparecer por igual.
  const inicios = [];
  for (let i = d.indice * d.lote; i < d.altura; i += d.workers * d.lote) inicios.push(i);

  // O worker só reserva memória para as linhas dele, não para a imagem inteira.
  wasm.preparar(
    d.cena, d.largura, d.altura, d.profundidade,
    d.angulo, d.abertura, d.semente,
    inicios.length * d.lote, d.lote,
  );
  const bytesPorLinha = d.largura * 4;

  const plano = passadas(d.amostras);
  for (let passada = 0; passada < plano.length; passada++) {
    for (let k = 0; k < inicios.length; k++) {
      const inicio = inicios[k];
      const quantidade = Math.min(d.lote, d.altura - inicio);
      const ponteiro = wasm.renderizar_faixa(inicio, k * d.lote, quantidade, plano[passada], passada) >>> 0;

      // Copia a faixa da memória do WebAssembly e envia sem cópia extra (transferable).
      const bytes = new Uint8ClampedArray(
        wasm.memory.buffer, ponteiro, quantidade * bytesPorLinha,
      ).slice();
      self.postMessage(
        { tipo: "faixa", id: d.id, inicio, quantidade, amostras: plano[passada], bytes },
        [bytes.buffer],
      );

      await respirar();
      if (d.id !== pedidoAtual) return; // chegou um pedido novo: abandona este
    }
  }

  self.postMessage({ tipo: "fim", id: d.id });
}
