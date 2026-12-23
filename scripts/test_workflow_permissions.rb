# Specs for the GitHub workflow permissions. Run: ruby scripts/test_workflow_permissions.rb
#
# A job that calls a reusable workflow (`uses: ./.github/workflows/x.yml`)
# hands it a token with the caller job's permissions, or the caller workflow's
# top-level permissions when the job sets none. GitHub rejects the whole run at
# startup when the called workflow, or any job in it, asks for more than that.
# These specs catch that before a release tag or a dry run finds it.
#
# Ruby because its standard library parses YAML; Python's does not.
require 'minitest/autorun'
require 'pathname'
require 'yaml'

module WorkflowPermissions
  ROOT = Pathname(__dir__).parent
  WORKFLOWS = ROOT.join('.github/workflows')
  LEVELS = { 'none' => 0, 'read' => 1, 'write' => 2 }.freeze
  ALL_SCOPES = %w[
    actions attestations checks contents deployments discussions id-token issues
    models packages pages pull-requests repository-projects security-events statuses
  ].freeze

  module_function

  def load(path)
    YAML.safe_load(path.read, aliases: true)
  end

  # A permissions value as { scope => level }; nil when it is not set.
  def expand(permissions)
    case permissions
    when nil then nil
    when 'read-all' then ALL_SCOPES.to_h { |s| [s, 'read'] }
    when 'write-all' then ALL_SCOPES.to_h { |s| [s, 'write'] }
    else permissions.to_h
    end
  end

  # The scopes in wanted that granted does not cover, as [scope, want, have].
  def shortfall(granted, wanted)
    wanted.filter_map do |scope, level|
      have = granted.fetch(scope, 'none')
      [scope, level, have] if LEVELS.fetch(level) > LEVELS.fetch(have)
    end
  end

  # Every job that calls a workflow in this repository.
  def local_calls
    WORKFLOWS.glob('*.yml').sort.flat_map do |path|
      workflow = load(path)
      (workflow['jobs'] || {}).filter_map do |job_id, job|
        uses = job['uses'].to_s
        next unless uses.start_with?('./.github/workflows/')

        { path: path, workflow: workflow, job_id: job_id, job: job, callee: ROOT.join(uses.delete_prefix('./')) }
      end
    end
  end
end

class ReusableWorkflowPermissionsTest < Minitest::Test
  include WorkflowPermissions

  def test_release_calls_qualify
    calls = local_calls.map { |c| [c[:path].basename.to_s, c[:job_id], c[:callee].basename.to_s] }
    assert_includes calls, ['release.yml', 'qualify', 'qualify.yml']
  end

  def test_callers_pass_what_the_called_workflow_asks_for
    calls = local_calls
    refute_empty calls

    calls.each do |call|
      caller = "#{call[:path].basename} job #{call[:job_id]}"
      callee_name = call[:callee].basename
      granted = expand(call[:job]['permissions']) || expand(call[:workflow]['permissions'])
      refute_nil granted, "#{caller} sets no permissions (neither on the job nor at the top level)"

      callee = load(call[:callee])
      top = expand(callee['permissions'])
      wanted = top ? [['top level', top]] : []
      (callee['jobs'] || {}).each do |job_id, job|
        wanted << ["job #{job_id}", expand(job['permissions']) || top]
      end

      wanted.each do |where, asks|
        refute_nil asks, "#{callee_name} #{where} sets no permissions"
        short = shortfall(granted, asks)
        assert_empty short,
                     "#{caller} passes #{granted} but #{callee_name} #{where} asks for #{asks}; " \
                     "missing [scope, wanted, passed]: #{short}"
      end
    end
  end
end

class ShortfallTest < Minitest::Test
  include WorkflowPermissions

  def test_write_covers_read
    assert_empty shortfall({ 'contents' => 'write' }, { 'contents' => 'read' })
  end

  def test_read_does_not_cover_write
    assert_equal [%w[contents write read]], shortfall({ 'contents' => 'read' }, { 'contents' => 'write' })
  end

  def test_an_absent_scope_is_none
    assert_equal [%w[id-token write none]], shortfall({ 'contents' => 'read' }, { 'id-token' => 'write' })
  end

  def test_write_all_covers_everything
    assert_empty shortfall(expand('write-all'), { 'contents' => 'write', 'id-token' => 'write' })
  end
end
