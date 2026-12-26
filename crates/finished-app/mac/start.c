// The first program of a test copy: starts Noura with the copy's own home, so
// it never reads your profile, your notes or your keychain.
#include <fcntl.h>
#include <mach-o/dyld.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

int main(void) {
  struct stat found;
  char program[4096];
  unsigned size = sizeof program;
  if (stat(TEST_HOME "/.throwaway", &found) || _NSGetExecutablePath(program, &size)) return 1;
  strcpy(strrchr(program, '/') + 1, "noura");
  setenv("HOME", TEST_HOME, 1);
  setenv("CFFIXED_USER_HOME", TEST_HOME, 1);
  setenv("RUST_LOG", "info", 1);
  if (chdir(TEST_HOME)) return 1;
  int log = open(TEST_HOME "/noura.log", O_WRONLY | O_CREAT | O_APPEND, 0600);
  dup2(log, 1);
  dup2(log, 2);
  execl(program, program, (char *)0);
  return 1;
}
