// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.gradle.flutter;

import java.io.File;
import java.util.ArrayList;
import java.util.List;
import javax.inject.Inject;
import org.gradle.api.DefaultTask;
import org.gradle.api.GradleException;
import org.gradle.api.provider.Property;
import org.gradle.api.tasks.Input;
import org.gradle.api.tasks.Internal;
import org.gradle.api.tasks.Optional;
import org.gradle.api.tasks.TaskAction;
import org.gradle.process.ExecOperations;
import org.gradle.work.DisableCachingByDefault;

/** Runs {@code dart run contract_broker_flutter <command>} at the root of the app. */
@DisableCachingByDefault(because = "it asks a broker, whose answer changes")
public abstract class FlutterContractTask extends DefaultTask {
  /** {@code publish} or {@code verify}. */
  @Input
  public abstract Property<String> getCommand();

  /** Where the search for the root of the app starts. */
  @Internal
  public abstract Property<String> getStartDirectory();

  /** The {@code local.properties} of the Android build, which names the Flutter SDK. */
  @Internal
  public abstract Property<String> getLocalProperties();

  @Input
  @Optional
  public abstract Property<String> getBroker();

  @Input
  @Optional
  public abstract Property<String> getEnvironment();

  @Input
  @Optional
  public abstract Property<String> getMode();

  @Input
  @Optional
  public abstract Property<String> getCurrentBranch();

  @Input
  @Optional
  public abstract Property<String> getDartExecutable();

  @Inject
  protected abstract ExecOperations getExecOperations();

  @TaskAction
  public void run() {
    File app = FlutterApp.root(new File(getStartDirectory().get()));
    // A program that is named wins: local.properties is then not even read.
    String dart =
        getDartExecutable().isPresent()
            ? getDartExecutable().get()
            : FlutterApp.dart(new File(getLocalProperties().get()));
    List<String> line = new ArrayList<>(List.of(dart, "run", "contract_broker_flutter"));
    line.add(getCommand().get());
    option(line, "--broker", getBroker());
    option(line, "--environment", getEnvironment());
    option(line, "--mode", getMode());
    if (getCommand().get().equals("publish")) {
      option(line, "--current-branch", getCurrentBranch());
    }
    int exit;
    try {
      exit =
          getExecOperations()
              .exec(
                  spec -> {
                    spec.commandLine(line);
                    spec.setWorkingDir(app);
                    spec.setIgnoreExitValue(true);
                  })
              .getExitValue();
    } catch (RuntimeException e) {
      throw new GradleException(
          "Dart cannot be started (" + dart + "): set flutter.sdk in android/local.properties "
              + "to the folder of the Flutter SDK",
          e);
    }
    if (exit != 0) {
      throw new GradleException(
          "contract_broker_flutter " + getCommand().get() + " failed (exit code " + exit
              + "); its messages are above");
    }
  }

  private static void option(List<String> line, String name, Property<String> value) {
    if (value.isPresent()) {
      line.add(name);
      line.add(value.get());
    }
  }
}
