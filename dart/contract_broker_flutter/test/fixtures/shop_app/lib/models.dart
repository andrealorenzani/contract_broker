// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

class Line {
  Line(this.sku, this.quantity);

  factory Line.fromJson(Map<String, dynamic> json) =>
      Line(json['sku'] as String, json['quantity'] as int);

  final String sku;
  final int quantity;

  Map<String, dynamic> toJson() => {'sku': sku, 'quantity': quantity};
}

class Buyer {
  Buyer({required this.email});

  factory Buyer.fromJson(Map<String, dynamic> json) {
    return Buyer(email: json['email'] as String);
  }

  final String email;
}

class Order {
  Order(this.id, this.total, this.paid, this.buyer, this.lines);

  factory Order.fromJson(Map<String, dynamic> json) {
    return Order(
      json['id'] as int,
      (json['total'] as num).toDouble(),
      json['paid'] as bool? ?? false,
      Buyer.fromJson(json['buyer'] as Map<String, dynamic>),
      (json['lines'] as List<dynamic>)
          .map((line) => Line.fromJson(line as Map<String, dynamic>))
          .toList(),
    );
  }

  final int id;
  final double total;
  final bool paid;
  final Buyer buyer;
  final List<Line> lines;
}

class NewOrder {
  NewOrder(this.reference, this.lines, this.tags, this.note, this.express);

  final String reference;
  final List<Line> lines;
  final List<String> tags;
  final String? note;
  final bool express;

  Map<String, dynamic> toJson() {
    return {
      'reference': reference,
      'lines': lines.map((line) => line.toJson()).toList(),
      'tags': tags,
      if (note != null) 'note': note,
      'express': express,
    };
  }
}

// As json_serializable writes it.
class Receipt {
  Receipt(this.number, this.amount);

  factory Receipt.fromJson(Map<String, dynamic> json) =>
      _$ReceiptFromJson(json);

  final String number;
  final int amount;

  Map<String, dynamic> toJson() => _$ReceiptToJson(this);
}

Receipt _$ReceiptFromJson(Map<String, dynamic> json) =>
    Receipt(json['number'] as String, json['amount'] as int);

Map<String, dynamic> _$ReceiptToJson(Receipt instance) => <String, dynamic>{
  'number': instance.number,
  'amount': instance.amount,
};

class Opaque {
  Opaque.fromJson(Map<String, dynamic> json) : all = json;

  final Map<String, dynamic> all;

  Map<String, dynamic> toJson() => Map.of(all);
}
