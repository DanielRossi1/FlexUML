---
flexuml: 1
type: object
title: 'Ordine #1042'
---

# Ordine #1042

Istantanea degli oggetti coinvolti nell'ordine #1042 al termine del checkout.

```flexuml
id: sample-object
elements:
- id: customer
  kind: object
  name: 'cliente : Cliente'
  x: 70.0
  y: 160.0
  width: 230.0
  height: 140.0
  attributes:
  - nome = "Giulia Rossi"
  - email = "giulia@example.it"
- id: order
  kind: object
  name: 'ordine : Ordine'
  x: 390.0
  y: 150.0
  width: 230.0
  height: 140.0
  attributes:
  - numero = "1042"
  - totale = 249,90 €
- id: line1
  kind: object
  name: 'riga1 : RigaOrdine'
  x: 720.0
  y: 60.0
  width: 230.0
  height: 140.0
  attributes:
  - quantita = 2
  - titolo = "UML 2.5"
- id: line2
  kind: object
  name: 'riga2 : RigaOrdine'
  x: 720.0
  y: 260.0
  width: 230.0
  height: 140.0
  attributes:
  - quantita = 1
  - titolo = "Cuffie"
- id: payment
  kind: object
  name: 'pagamento : PagamentoCarta'
  x: 710.0
  y: 460.0
  width: 230.0
  height: 140.0
  attributes:
  - importo = 249,90 €
  - esito = OK
relationships:
- id: l1
  kind: link
  from: customer
  to: order
  label: effettua
- id: l2
  kind: link
  from: order
  to: line1
  label: contiene
  source_multiplicity: '1'
  target_multiplicity: '1'
- id: l3
  kind: link
  from: order
  to: line2
  label: contiene
  source_multiplicity: '1'
  target_multiplicity: '1'
- id: l4
  kind: link
  from: order
  to: payment
  label: paga con
```
