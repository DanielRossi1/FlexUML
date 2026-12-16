---
flexuml: 1
type: state
title: Ciclo di vita dell'ordine
---

# Ciclo di vita dell'ordine

Stati e transizioni di un ordine, dal bozza alla consegna o all'annullamento.

```flexuml
id: sample-state
elements:
- id: start
  kind: initial_pseudo
  name: ''
  x: 55.0
  y: 135.0
  width: 32.0
  height: 32.0
- id: draft
  kind: state
  name: Bozza
  x: 150.0
  y: 105.0
  width: 200.0
  height: 92.0
- id: confirmed
  kind: state
  name: Confermato
  x: 500.0
  y: 105.0
  width: 200.0
  height: 92.0
  attributes:
  - entry / riservaScorte()
- id: shipped
  kind: state
  name: Spedito
  x: 830.0
  y: 105.0
  width: 200.0
  height: 92.0
  attributes:
  - do / traccia spedizione
- id: delivered
  kind: state
  name: Consegnato
  x: 830.0
  y: 310.0
  width: 200.0
  height: 92.0
- id: cancelled
  kind: state
  name: Annullato
  x: 150.0
  y: 310.0
  width: 200.0
  height: 92.0
- id: end_ok
  kind: final_state
  name: ''
  x: 910.0
  y: 460.0
  width: 40.0
  height: 40.0
- id: end_ko
  kind: final_state
  name: ''
  x: 230.0
  y: 460.0
  width: 40.0
  height: 40.0
relationships:
- id: t1
  kind: transition
  from: start
  to: draft
- id: t2
  kind: transition
  from: draft
  to: confirmed
  label: conferma [righe > 0]
- id: t3
  kind: transition
  from: confirmed
  to: shipped
  label: spedisci()
- id: t4
  kind: transition
  from: shipped
  to: delivered
  label: consegna()
- id: t5
  kind: transition
  from: delivered
  to: end_ok
  label: firmato
- id: t6
  kind: transition
  from: draft
  to: cancelled
  label: annulla
- id: t7
  kind: transition
  from: confirmed
  to: cancelled
  label: annulla [non pagato]
- id: t8
  kind: transition
  from: cancelled
  to: end_ko
```
