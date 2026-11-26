// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import java.util.ArrayList;
import java.util.List;
import org.objectweb.asm.Type;

/**
 * A Java type with its generic arguments.
 *
 * @param name a primitive keyword, an internal class name, {@code []} for arrays (the element is
 *     the argument) or {@code ?X} for the type variable X
 */
public record TypeRef(String name, List<TypeRef> args) {
  /** {@code java.lang.Object}. */
  public static final TypeRef OBJECT = of("java/lang/Object");

  /** {@code java.lang.String}. */
  public static final TypeRef STRING = of("java/lang/String");

  /** A type without arguments. */
  public static TypeRef of(String name) {
    return new TypeRef(name, List.of());
  }

  /** A type with arguments. */
  public static TypeRef of(String name, TypeRef... args) {
    return new TypeRef(name, List.of(args));
  }

  /** The erased type of a descriptor. */
  public static TypeRef of(Type type) {
    return switch (type.getSort()) {
      case Type.ARRAY -> {
        TypeRef element = of(type.getElementType());
        for (int i = 0; i < type.getDimensions(); i++) {
          element = of("[]", element);
        }
        yield element;
      }
      case Type.OBJECT -> of(type.getInternalName());
      default -> of(type.getClassName());
    };
  }

  /** The type of a descriptor or of a generic signature. */
  public static TypeRef parse(String signature) {
    return new Parser(signature).type();
  }

  /** The argument at the position, else Object. */
  public TypeRef arg(int index) {
    return index < args.size() ? args.get(index) : OBJECT;
  }

  /** Parameters and return type of a method. */
  public record Method(List<TypeRef> parameters, TypeRef result) {
    /** Reads the generic signature when there is one, else the descriptor. */
    public static Method of(String descriptor, String signature) {
      Method erased = parse(descriptor);
      if (signature == null) {
        return erased;
      }
      Method generic = parse(signature);
      // Signatures of constructors may omit synthetic parameters: keep the descriptor then.
      return generic.parameters().size() == erased.parameters().size()
          ? generic
          : new Method(erased.parameters(), generic.result());
    }

    private static Method parse(String text) {
      Parser parser = new Parser(text);
      parser.formals();
      parser.position++;
      List<TypeRef> parameters = new ArrayList<>();
      while (parser.peek() != ')') {
        parameters.add(parser.type());
      }
      parser.position++;
      return new Method(parameters, parser.type());
    }
  }

  /** Type variables and generic supertypes of a class. */
  public record Declaration(List<String> variables, TypeRef superType, List<TypeRef> interfaces) {
    /** Parses a class signature. */
    public static Declaration parse(String signature) {
      Parser parser = new Parser(signature);
      List<String> variables = parser.formals();
      TypeRef superType = parser.type();
      List<TypeRef> interfaces = new ArrayList<>();
      while (parser.position < signature.length()) {
        interfaces.add(parser.type());
      }
      return new Declaration(variables, superType, interfaces);
    }
  }

  private static final class Parser {
    private final String text;
    private int position;

    Parser(String text) {
      this.text = text;
    }

    char peek() {
      return text.charAt(position);
    }

    List<String> formals() {
      List<String> names = new ArrayList<>();
      if (peek() != '<') {
        return names;
      }
      position++;
      while (peek() != '>') {
        int colon = text.indexOf(':', position);
        names.add(text.substring(position, colon));
        position = colon;
        while (peek() == ':') {
          position++;
          if (peek() != ':' && peek() != '>') {
            if (peek() == 'L' || peek() == 'T' || peek() == '[') {
              type();
            }
          }
        }
      }
      position++;
      return names;
    }

    TypeRef type() {
      char kind = text.charAt(position++);
      switch (kind) {
        case '[':
          return TypeRef.of("[]", type());
        case 'T': {
          int end = text.indexOf(';', position);
          String name = text.substring(position, end);
          position = end + 1;
          return TypeRef.of("?" + name);
        }
        case 'L':
          return classType();
        default:
          return TypeRef.of(Type.getType(String.valueOf(kind)).getClassName());
      }
    }

    private TypeRef classType() {
      StringBuilder name = new StringBuilder();
      List<TypeRef> args = new ArrayList<>();
      while (true) {
        char next = text.charAt(position++);
        if (next == ';') {
          return new TypeRef(name.toString(), List.copyOf(args));
        } else if (next == '<') {
          while (peek() != '>') {
            if (peek() == '*') {
              position++;
              args.add(OBJECT);
            } else {
              if (peek() == '+' || peek() == '-') {
                position++;
              }
              args.add(type());
            }
          }
          position++;
        } else if (next == '.') {
          // An inner class of a generic class: its own arguments replace the outer ones.
          name.append('$');
          args.clear();
        } else {
          name.append(next);
        }
      }
    }
  }
}
