from hyalos import task

# The record counter (docs/plans/hyalos-preview, Slice 6): the second bounded task, against the SDK
# generated from ./contract. It asks nothing and touches nothing. It reads every data record the SDK
# decodes, so a record that is not UTF-8 is not counted, and finishes with the count in decimal.

task.finish(str(len(task.read_inputs())))
