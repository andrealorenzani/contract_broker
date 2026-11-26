// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis.clients;

import name.andrealorenzani.contractbroker.analysis.ProjectClasses.Member;
import java.util.ArrayList;
import java.util.List;

/**
 * One evaluation of a method.
 *
 * @param stack the methods being evaluated, the current one first
 * @param path distinguishes the places this evaluation was reached from, to name its objects
 * @param depth how many helper calls lead here from the root
 * @param root the method the evaluation started from
 * @param record whether the calls found here are recorded
 */
record Frame(List<Member> stack, String path, int depth, String root, boolean record) {

  static Frame root(Member member, boolean record) {
    return new Frame(List.of(member), member.key(), 0, member.key(), record);
  }

  static Frame auxiliary(Member member) {
    return root(member, false);
  }

  Member member() {
    return stack.get(0);
  }

  Frame call(Member callee, int instruction) {
    List<Member> deeper = new ArrayList<>();
    deeper.add(callee);
    deeper.addAll(stack);
    return new Frame(
        List.copyOf(deeper), path + "@" + instruction, depth + 1, root, record);
  }

  boolean isRunning(Member callee) {
    return stack.stream().anyMatch(m -> m.key().equals(callee.key()));
  }
}
